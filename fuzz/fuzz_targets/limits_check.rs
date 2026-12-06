// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The uncapped differential (ADR-0061): cursor against oracle, and
//! `nth_or_end` against forward iteration, on rules decoded from bytes with
//! no cap on INTERVAL, the index or DTSTART. Shared by the `limits` fuzz
//! target and its fixed-seed run in
//! crates/occur-icu/tests/limits_differential.rs.
//!
//! Inputs are biased toward the limits where the round-5 bugs were: INTERVAL
//! at 1, 2, 2^31 - 1, 2^31, 2^32 - 1 and the largest value that still fits
//! once in the calendar; indexes at 2^63 - 1, 2^63, u64::MAX and around
//! COUNT and the members found; DTSTART in the first and last 100 years of
//! each calendar's range. The work per input is bounded by comparing at most
//! LIMIT members, by a horizon of a few periods for the oracle, and by a
//! step budget (the `step-count` feature) instead of wall-clock time.

use occur::__internal::Strategy;
use occur::civil::{Date, DateTime};
use occur::options::Options;
use occur::query::{EndReason, Nth};
use occur::sets::RecurrenceSet;
use occur::spec::calendar::{CLDR_CALENDARS, CalendarProvider};
use occur::spec::range::MAX_CIVIL;
use occur_icu::IcuCalendars;
use std::sync::{Arc, OnceLock};

/// Members compared per input.
pub const LIMIT: usize = 400;
/// Steps (periods visited) one call may take before it fails.
pub const STEP_BUDGET: u64 = 8_000_000;

/// What one input exercised, for the test's report.
#[derive(Default, Debug, Clone, Copy)]
pub struct Outcome {
    /// The input parsed into a set.
    pub parsed: bool,
    /// Cursor and oracle were compared.
    pub compared: bool,
    /// `nth_or_end` calls checked against iteration.
    pub nth_checked: u32,
    /// Index values answered `Error::StepBudgetExceeded` (ADR-0063): a set
    /// with no closed form and an index whose walk needs more than the
    /// library's default step budget. Not compared (there is no answer), but
    /// the call must have spent the whole budget first.
    pub nth_budget: u32,
    /// Index values past the first LIMIT members checked by walking the
    /// iterator to them (ADR-0063; the pre-0.1.0 fuzzer skipped every one of these).
    pub nth_walked: u32,
}

/// Byte reader with a deterministic fallback once the input runs out.
struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
    x: u64,
}

impl Bytes<'_> {
    fn u8(&mut self) -> u8 {
        if let Some(&b) = self.data.get(self.pos) {
            self.pos += 1;
            return b;
        }
        self.x ^= self.x << 13;
        self.x ^= self.x >> 7;
        self.x ^= self.x << 17;
        self.x.to_le_bytes()[0]
    }
    fn u64(&mut self) -> u64 {
        let mut v = 0u64;
        for _ in 0..8 {
            v = (v << 8) | u64::from(self.u8());
        }
        v
    }
    fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.u64() % n }
    }
}

/// Gregorian day range `[first, last]` a calendar can represent, clipped to
/// the years DTSTART can be written in (0001 to 9999). `None` for the native
/// Gregorian calendar (no RSCALE).
fn calendar_days(name: Option<&str>) -> (i64, i64) {
    let lo = Date::new(1, 1, 1).map_or(0, Date::days);
    let hi = MAX_CIVIL.date().days();
    let Some(name) = name else { return (lo, hi) };
    static CACHE: OnceLock<Vec<(&'static str, i64, i64)>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| {
        CLDR_CALENDARS
            .iter()
            .filter_map(|c| {
                let cal = IcuCalendars::new().calendar(c.name)?;
                let ok = |z: i64| cal.date_from_days(z).is_ok();
                // Bisect for the first and last representable day; ICU
                // calendars cover one contiguous span.
                let mid = (lo + hi) / 2;
                let probe = [mid, lo, hi, lo + 365 * 1000, hi - 365 * 1000];
                let inside = probe.into_iter().find(|&z| ok(z))?;
                let (mut a, mut b) = (lo, inside);
                if ok(a) {
                    b = a;
                } else {
                    while b - a > 1 {
                        let m = a + (b - a) / 2;
                        if ok(m) { b = m } else { a = m }
                    }
                }
                let first = b;
                let (mut a, mut b) = (inside, hi);
                if ok(b) {
                    a = b;
                } else {
                    while b - a > 1 {
                        let m = a + (b - a) / 2;
                        if ok(m) { a = m } else { b = m }
                    }
                }
                Some((c.name, first, a))
            })
            .collect()
    });
    cache
        .iter()
        .find(|(n, _, _)| *n == name)
        .map_or((lo, hi), |&(_, a, b)| (a, b))
}

const FREQS: &[(&str, i64)] = &[
    ("YEARLY", 366 * 86_400),
    ("MONTHLY", 31 * 86_400),
    ("WEEKLY", 7 * 86_400),
    ("DAILY", 86_400),
    ("HOURLY", 3_600),
    ("MINUTELY", 60),
    ("SECONDLY", 1),
];

const ZONES: &[&str] = &[
    "America/New_York",
    "Pacific/Kiritimati",
    "Australia/Lord_Howe",
    "Europe/London",
    "Pacific/Apia",
];

/// One decoded input: the content lines and the indexes to ask for.
pub struct Case {
    pub text: String,
    pub indexes: Vec<u64>,
    /// Oracle horizon: a few periods past DTSTART, at most the range end.
    pub horizon: DateTime,
    pub count: Option<u32>,
}

pub fn decode(data: &[u8]) -> Case {
    let seed = data.iter().fold(0x9E37_79B9_7F4A_7C15u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
    });
    let mut r = Bytes {
        data,
        pos: 0,
        x: seed | 1,
    };
    // Calendar: native Gregorian or any CLDR calendar the ICU provider has.
    static SUPPORTED: OnceLock<Vec<&'static str>> = OnceLock::new();
    let supported = SUPPORTED.get_or_init(|| {
        CLDR_CALENDARS
            .iter()
            .map(|c| c.name)
            .filter(|n| IcuCalendars::new().calendar(n).is_some())
            .collect()
    });
    let ci = r.below(supported.len() as u64 + 1) as usize;
    let cal = ci.checked_sub(1).map(|i| supported[i]);
    let calendar = cal.and_then(|n| IcuCalendars::new().calendar(n));
    let max_mday = calendar
        .as_ref()
        .map_or(31, |c| u64::from(c.max_days_in_month()));
    let (first, last) = calendar_days(cal);
    let (freq, unit) = FREQS[r.below(FREQS.len() as u64) as usize];
    let sub_daily = unit < 86_400;

    // DTSTART day: first or last 100 years of the calendar, or anywhere.
    let span = last - first;
    let day = match r.below(3) {
        0 => first + r.below(36_525.min(span as u64 + 1)) as i64,
        1 => last - r.below(36_525.min(span as u64 + 1)) as i64,
        _ => first + r.below(span as u64 + 1) as i64,
    };
    let d = Date::from_days(day);
    let (h, mi, s) = if sub_daily || r.below(2) == 0 {
        (r.below(24) as u8, r.below(60) as u8, r.below(60) as u8)
    } else {
        (9, 0, 0)
    };
    let date = format!("{:04}{:02}{:02}", d.year(), d.month(), d.day());
    let time = format!("{date}T{h:02}{mi:02}{s:02}");
    let (dtstart, value) = match r.below(4) {
        0 if !sub_daily => (format!("DTSTART;VALUE=DATE:{date}"), date.clone()),
        1 => (format!("DTSTART:{time}Z"), format!("{time}Z")),
        2 => {
            let z = ZONES[r.below(ZONES.len() as u64) as usize];
            (format!("DTSTART;TZID={z}:{time}"), time.clone())
        }
        _ => (format!("DTSTART:{time}"), time.clone()),
    };

    // INTERVAL across the whole u32 range, biased toward the limits.
    let periods_to_end = ((MAX_CIVIL.date().days() - day) * 86_400 / unit).max(1);
    let fits_once = u32::try_from(periods_to_end).unwrap_or(u32::MAX);
    let interval: u32 = match r.below(9) {
        0 => 1,
        1 => 2,
        2 => (1 << 31) - 1,
        3 => 1 << 31,
        4 => u32::MAX,
        5 => fits_once,
        6 => fits_once.saturating_add(1),
        7 => 1 + r.below(400) as u32,
        _ => (r.u64() as u32).max(1),
    };

    let mut rule = String::new();
    if let Some(c) = cal {
        rule.push_str(&format!("RSCALE={};", c.to_ascii_uppercase()));
    }
    rule.push_str(&format!("FREQ={freq};INTERVAL={interval}"));
    let parts = r.u64();
    let bit = |i: u32| parts >> i & 1 == 1;
    let mut by = false;
    if bit(0) {
        let max_month = calendar.as_ref().map_or(12, |c| u64::from(c.max_month()));
        let m = 1 + r.below(max_month);
        let leap_ok = calendar
            .as_ref()
            .is_some_and(|c| c.leap_month_possible(m as u8));
        let leap = if leap_ok && bit(1) { "L" } else { "" };
        rule.push_str(&format!(";BYMONTH={m}{leap}"));
        by = true;
    }
    if bit(2) && freq != "WEEKLY" {
        by = true;
        let v = 1 + r.below(max_mday) as i64;
        let v = if bit(3) { -v } else { v };
        rule.push_str(&format!(";BYMONTHDAY={v}"));
    }
    if bit(4) {
        const WD: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
        let a = WD[r.below(7) as usize];
        let b = WD[r.below(7) as usize];
        let ord = if bit(5) && matches!(freq, "YEARLY" | "MONTHLY") {
            let o = 1 + r.below(5) as i64;
            format!("{}", if bit(6) { -o } else { o })
        } else {
            String::new()
        };
        rule.push_str(&format!(";BYDAY={ord}{a},{b}"));
        by = true;
    }
    if bit(7) && by && !sub_daily {
        let p = 1 + r.below(3) as i64;
        rule.push_str(&format!(";BYSETPOS={}", if bit(8) { -p } else { p }));
    }
    if bit(9) && cal.is_some() {
        rule.push_str([";SKIP=OMIT", ";SKIP=BACKWARD", ";SKIP=FORWARD"][r.below(3) as usize]);
    }
    let count = if bit(10) {
        let c = if bit(11) && !sub_daily {
            u32::MAX
        } else {
            1 + r.below(5_000) as u32
        };
        rule.push_str(&format!(";COUNT={c}"));
        Some(c)
    } else {
        None
    };
    let mut text = format!("{dtstart}\nRRULE:{rule}");
    // EXDATE / RDATE: DTSTART itself, or the same value type a day later.
    if bit(12) {
        text.push_str(&format!("\nEXDATE{}", &dtstart["DTSTART".len()..]));
    }
    if bit(13) {
        let nd = Date::from_days((day + 1).min(MAX_CIVIL.date().days()));
        let nd = format!("{:04}{:02}{:02}", nd.year(), nd.month(), nd.day());
        let rv = value.replacen(&date, &nd, 1);
        let params = dtstart["DTSTART".len()..].split(':').next().unwrap_or("");
        text.push_str(&format!("\nRDATE{params}:{rv}"));
    }

    // Indexes across the whole u64 range, biased toward the limits.
    let mut indexes = vec![
        0,
        1,
        i64::MAX as u64,
        1 << 63,
        u64::MAX,
        r.u64(),
        r.below(2_000),
        // ADR-0063: indexes between the first members and past the step
        // budget, log-uniform, which the pre-0.1.0 fuzzer skipped for walked sets.
        (1u64 << r.below(24)) + r.below(1 << 10),
        (1u64 << r.below(40)) + r.below(1 << 10),
    ];
    if let Some(c) = count {
        let c = u64::from(c);
        indexes.extend([c - 1, c, c + 1]);
    }

    // Oracle horizon: a bounded number of periods past DTSTART.
    let periods: i64 = match freq {
        "YEARLY" => 24,
        "MONTHLY" => 60,
        "WEEKLY" => 120,
        "DAILY" => 400,
        _ => 600,
    };
    let start = DateTime::new(d, h, mi, s).map_or(0, DateTime::civil_seconds);
    let reach = i128::from(periods) * i128::from(interval) * i128::from(unit);
    let end = (i128::from(start) + reach).min(i128::from(MAX_CIVIL.civil_seconds()));
    let horizon = DateTime::from_civil_seconds(i64::try_from(end).unwrap_or(i64::MAX));
    Case {
        text,
        indexes,
        horizon,
        count,
    }
}

fn options() -> Options {
    Options::default().with_calendars(Arc::new(IcuCalendars::new()))
}

/// Run the differential on one input; panics on a disagreement or when a
/// call exceeds [`STEP_BUDGET`].
pub fn check(data: &[u8]) -> Outcome {
    let case = decode(data);
    run(&case)
}

pub fn run(case: &Case) -> Outcome {
    let mut out = Outcome::default();
    let text = &case.text;
    let Ok(set) = RecurrenceSet::parse_with(text, &options()) else {
        return out;
    };
    out.parsed = true;

    // 1. Cursor against oracle up to the horizon.
    occur::__internal::steps::reset(STEP_BUDGET);
    let cursor = set.expand(Strategy::Cursor, case.horizon, LIMIT);
    occur::__internal::steps::reset(STEP_BUDGET);
    let oracle = set.expand(Strategy::Oracle, case.horizon, LIMIT);
    match (cursor, oracle) {
        (Ok(c), Ok(o)) => {
            assert_eq!(
                c, o,
                "cursor and oracle differ (horizon {}): {text}",
                case.horizon
            );
            out.compared = true;
        }
        (Err(_), Err(_)) => {}
        (c, o) => panic!("one strategy failed: cursor {c:?}, oracle {o:?}: {text}"),
    }

    // 2. nth_or_end against forward iteration. The library's default step
    // budget (ADR-0063) applies to nth_or_end; the `step-count` budget
    // (twice as large) catches any walk that escapes it.
    occur::__internal::steps::reset(STEP_BUDGET);
    let Ok(mut it) = set.iter() else { return out };
    let members: Vec<_> = it.by_ref().take(LIMIT).collect();
    let ended = if members.len() < LIMIT {
        Some(it.end_reason().expect("an ended iterator has a reason"))
    } else {
        None
    };
    let closed = set.nth_is_closed_form();
    // ADR-0063: the reason the set ends, computed within the budget, must be
    // the one iteration reports.
    if let Some(why) = ended {
        occur::__internal::steps::reset(STEP_BUDGET);
        match set.end_reason() {
            Ok(w) => assert_eq!(w, why, "end_reason: {text}"),
            Err(e) => panic!(
                "end_reason failed on a set of {} members: {e}: {text}",
                members.len()
            ),
        }
    }
    for &n in &case.indexes {
        occur::__internal::steps::reset(STEP_BUDGET);
        let got = match set.nth_or_end(n) {
            Ok(g) => g,
            Err(occur::Error::StepBudgetExceeded { steps }) => {
                // Only a walk can run out, and only after the whole budget.
                assert!(!closed, "closed form ran out of steps at {n}: {text}");
                assert!(
                    occur::__internal::steps::steps() > steps,
                    "budget error after {} of {steps} steps: {text}",
                    occur::__internal::steps::steps()
                );
                out.nth_budget += 1;
                continue;
            }
            Err(e) => panic!("nth_or_end({n}) failed: {e}: {text}"),
        };
        if let Nth::Beyond { bound } = got {
            let c = case.count.map(u64::from);
            assert!(c.is_some(), "Beyond without COUNT at {n}: {text}");
            assert!(n >= bound, "Beyond({bound}) at {n}: {text}");
            assert!(
                bound >= members.len() as u64,
                "Beyond({bound}) under the members: {text}"
            );
            out.nth_checked += 1;
            continue;
        }
        let idx = usize::try_from(n).ok();
        match (idx.and_then(|i| members.get(i)), ended) {
            (Some(m), _) => {
                assert_eq!(got, Nth::Instance(m.clone()), "nth_or_end({n}): {text}")
            }
            (None, Some(why)) => assert_eq!(got, Nth::End(why), "nth_or_end({n}): {text}"),
            (None, None) => match &got {
                Nth::Instance(o) => {
                    // Found within the budget, so the iterator reaches it
                    // within the step-count budget too: compare.
                    occur::__internal::steps::reset(STEP_BUDGET);
                    let walked = set.iter().expect("iter").nth(idx.expect("walked index"));
                    assert_eq!(walked.as_ref(), Some(o), "nth_or_end({n}) walked: {text}");
                    out.nth_walked += 1;
                }
                Nth::End(why) => {
                    occur::__internal::steps::reset(STEP_BUDGET);
                    if let Ok(w) = set.end_reason() {
                        assert_eq!(*why, w, "nth_or_end({n}) reason vs end_reason: {text}");
                    }
                    // COUNT counts the rule's instances before EXDATE removes
                    // any (§3.8.5.3), so each EXDATE value can end the set one
                    // index earlier.
                    if let (EndReason::Count, Some(c)) = (why, case.count) {
                        let ex = text.matches("\nEXDATE").count() as u64;
                        assert!(n + ex >= u64::from(c), "COUNT ended before {n}: {text}");
                    }
                }
                other => panic!("nth_or_end({n}) = {other:?}: {text}"),
            },
        }
        out.nth_checked += 1;
    }
    out
}
