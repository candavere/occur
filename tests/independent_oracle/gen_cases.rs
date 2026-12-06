// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Seeded random recurrence sets for the independent-oracle comparison:
//! zoned DTSTARTs placed around real DST transitions (and UTC, floating
//! and DATE ones), every FREQ from YEARLY to SECONDLY, every BYxxx part
//! where RFC 5545 allows it, BYSETPOS, COUNT or UNTIL, and RDATE values.
//! EXDATE values and overrides are drawn from the oracle's members in
//! main.rs, so they hit instances. Like the oracle, this file does not use
//! the library.

use crate::oracle::Civil;

/// SplitMix64: small, fixed, reproducible.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in lo..=hi.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    /// True with probability pct / 100.
    pub fn pct(&mut self, pct: u64) -> bool {
        self.next() % 100 < pct
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.next() as usize % v.len()]
    }
}

/// Zones with DST rules of different shapes: northern and southern
/// hemisphere, 30-minute DST (Lord_Howe), negative DST (Dublin), midnight
/// transitions (Havana, Santiago), a 45-minute offset (Chatham), a
/// half-hour offset (St_Johns), a skipped calendar day (Apia, 2011-12-30)
/// and a zone without DST (Kolkata).
pub const ZONES: &[&str] = &[
    "America/New_York",
    "Europe/London",
    "Europe/Dublin",
    "Australia/Lord_Howe",
    "America/Santiago",
    "America/Havana",
    "Pacific/Chatham",
    "America/St_Johns",
    "Pacific/Apia",
    "Asia/Kolkata",
    "Europe/Berlin",
    "America/Sao_Paulo",
];

pub const FREQS: &[&str] = &[
    "YEARLY", "MONTHLY", "WEEKLY", "DAILY", "HOURLY", "MINUTELY", "SECONDLY",
];

const WD: &[&str] = &["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenKind {
    Zoned,
    Utc,
    Floating,
    Date,
}

/// A generated case before EXDATE and overrides are added.
#[derive(Clone, Debug)]
pub struct Case {
    pub kind: GenKind,
    pub tzid: Option<&'static str>,
    pub freq: &'static str,
    pub interval: i64,
    pub lines: Vec<String>,
    /// Comparison horizon, seconds after DTSTART's key.
    pub span: i64,
}

pub fn fmt_dt(c: Civil) -> String {
    let (y, m, d) = c.ymd();
    let (h, mi, s) = c.hms();
    format!("{y:04}{m:02}{d:02}T{h:02}{mi:02}{s:02}")
}

pub fn fmt_date(c: Civil) -> String {
    let (y, m, d) = c.ymd();
    format!("{y:04}{m:02}{d:02}")
}

/// A value of the case's kind in content-line form, with `name`.
pub fn value_line(name: &str, kind: GenKind, tzid: Option<&str>, c: &[Civil]) -> String {
    match kind {
        GenKind::Zoned => format!(
            "{name};TZID={}:{}",
            tzid.unwrap(),
            c.iter().map(|&x| fmt_dt(x)).collect::<Vec<_>>().join(",")
        ),
        GenKind::Utc => format!(
            "{name}:{}",
            c.iter()
                .map(|&x| format!("{}Z", fmt_dt(x)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        GenKind::Floating => format!(
            "{name}:{}",
            c.iter().map(|&x| fmt_dt(x)).collect::<Vec<_>>().join(",")
        ),
        GenKind::Date => format!(
            "{name};VALUE=DATE:{}",
            c.iter().map(|&x| fmt_date(x)).collect::<Vec<_>>().join(",")
        ),
    }
}

fn some<T: Clone>(rng: &mut Rng, n_max: i64, mut f: impl FnMut(&mut Rng) -> T) -> Vec<T> {
    (0..rng.range(1, n_max)).map(|_| f(rng)).collect()
}

fn join<T: ToString>(v: &[T]) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// A DTSTART near a DST transition of `tzid`, as local civil time.
fn near_transition(rng: &mut Rng, tzid: &str, sub_daily: bool) -> Civil {
    let tz = jiff::tz::db().get(tzid).expect("zone");
    let year = if tzid == "Pacific/Apia" && rng.pct(40) {
        2011
    } else {
        rng.range(2005, 2030)
    };
    let from = crate::oracle::days_from_civil(year, 1, 1) * 86_400 + rng.range(0, 360 * 86_400);
    let ts = jiff::Timestamp::from_second(from).unwrap();
    let t = tz
        .following(ts)
        .next()
        .map_or(from, |tr| tr.timestamp().as_second());
    // Up to three days before the transition and one after (eight hours
    // before and one after for sub-daily rules), on a minute, quarter-hour
    // or arbitrary second.
    let mut at = if sub_daily {
        t + rng.range(-8 * 3600, 3600)
    } else {
        t + rng.range(-3 * 86_400, 86_400)
    };
    match rng.range(0, 2) {
        0 => at -= at.rem_euclid(900),
        1 => at -= at.rem_euclid(60),
        _ => {}
    }
    let z = jiff::Timestamp::from_second(at)
        .unwrap()
        .to_zoned_datetime(tz);
    let d = z.datetime();
    Civil::new(
        d.year() as i64,
        d.month() as i64,
        d.day() as i64,
        d.hour() as i64,
        d.minute() as i64,
        d.second() as i64,
    )
}

/// One random case.
pub fn case(rng: &mut Rng) -> Case {
    let kind = match rng.range(0, 99) {
        0..=69 => GenKind::Zoned,
        70..=79 => GenKind::Utc,
        80..=89 => GenKind::Floating,
        _ => GenKind::Date,
    };
    let tzid = (kind == GenKind::Zoned).then(|| *rng.pick(ZONES));
    let freq = if kind == GenKind::Date {
        *rng.pick(&FREQS[..4])
    } else {
        match rng.range(0, 99) {
            0..=14 => "YEARLY",
            15..=32 => "MONTHLY",
            33..=50 => "WEEKLY",
            51..=68 => "DAILY",
            69..=80 => "HOURLY",
            81..=92 => "MINUTELY",
            _ => "SECONDLY",
        }
    };
    let sub_daily = matches!(freq, "HOURLY" | "MINUTELY" | "SECONDLY");
    let dtstart = match tzid {
        Some(t) => near_transition(rng, t, sub_daily),
        None => {
            let day = rng.range(
                crate::oracle::days_from_civil(2000, 1, 1),
                crate::oracle::days_from_civil(2035, 12, 31),
            );
            let s = if kind == GenKind::Date {
                0
            } else {
                rng.range(0, 86_399)
            };
            Civil(day * 86_400 + s)
        }
    };
    let interval = match rng.range(0, 9) {
        0..=4 => 1,
        5..=7 => rng.range(2, 4),
        8 => rng.range(5, 13),
        _ => *rng.pick(&[7i64, 15, 25, 45, 90]),
    };
    let mut parts = vec![format!("FREQ={freq}")];
    if interval != 1 || rng.pct(10) {
        parts.push(format!("INTERVAL={interval}"));
    }
    let (_, m0, _) = dtstart.ymd();
    let mut by = 0;
    if rng.pct(if freq == "YEARLY" { 45 } else { 20 }) {
        let mut v = some(rng, 3, |r| r.range(1, 12));
        if rng.pct(50) {
            v.push(m0);
        }
        v.sort();
        v.dedup();
        parts.push(format!("BYMONTH={}", join(&v)));
        by += 1;
    }
    let weekno = freq == "YEARLY" && rng.pct(15);
    if weekno {
        let v = some(rng, 2, |r| {
            let n = r.range(1, 53);
            if r.pct(30) { -n } else { n }
        });
        parts.push(format!("BYWEEKNO={}", join(&v)));
        by += 1;
    }
    // RFC 5545: BYYEARDAY is not for DAILY, WEEKLY or MONTHLY.
    if matches!(freq, "YEARLY" | "HOURLY" | "MINUTELY" | "SECONDLY") && rng.pct(12) {
        let v = some(rng, 3, |r| {
            let n = r.range(1, 366);
            if r.pct(30) { -n } else { n }
        });
        parts.push(format!("BYYEARDAY={}", join(&v)));
        by += 1;
    }
    // RFC 5545: BYMONTHDAY is not for WEEKLY.
    if freq != "WEEKLY" && rng.pct(25) {
        let v = some(rng, 3, |r| {
            let n = r.range(1, 31);
            if r.pct(25) { -n } else { n }
        });
        parts.push(format!("BYMONTHDAY={}", join(&v)));
        by += 1;
    }
    if rng.pct(40) {
        // Numbered BYDAY only in MONTHLY and YEARLY, never with BYWEEKNO
        // (§3.3.10, erratum 3779).
        let numbered_ok = matches!(freq, "MONTHLY" | "YEARLY") && !weekno;
        let in_year = freq == "YEARLY" && !parts.iter().any(|p| p.starts_with("BYMONTH="));
        let v = some(rng, 3, |r| {
            let w = *r.pick(WD);
            if numbered_ok && r.pct(40) {
                let n = if in_year {
                    r.range(1, 53)
                } else {
                    r.range(1, 5)
                };
                let n = if r.pct(35) { -n } else { n };
                format!("{n}{w}")
            } else {
                w.to_string()
            }
        });
        parts.push(format!("BYDAY={}", join(&v)));
        by += 1;
    }
    if kind != GenKind::Date {
        if rng.pct(if sub_daily { 25 } else { 20 }) {
            // Biased to the small hours, where transitions are.
            let v = some(rng, 3, |r| {
                if r.pct(60) {
                    r.range(0, 4)
                } else {
                    r.range(0, 23)
                }
            });
            let mut v = v;
            v.sort();
            v.dedup();
            parts.push(format!("BYHOUR={}", join(&v)));
            by += 1;
        }
        if rng.pct(20) {
            let mut v = some(rng, 3, |r| {
                let any = r.range(0, 59);
                *r.pick(&[0i64, 15, 30, 45, any])
            });
            v.sort();
            v.dedup();
            parts.push(format!("BYMINUTE={}", join(&v)));
            by += 1;
        }
        if rng.pct(10) {
            let mut v = some(rng, 2, |r| r.range(0, 59));
            v.sort();
            v.dedup();
            parts.push(format!("BYSECOND={}", join(&v)));
            by += 1;
        }
    }
    if by > 0 && rng.pct(22) {
        let v = some(rng, 2, |r| {
            let n = r.range(1, 6);
            if r.pct(50) { -n } else { n }
        });
        parts.push(format!("BYSETPOS={}", join(&v)));
    }
    if rng.pct(20) {
        parts.push(format!("WKST={}", rng.pick(WD)));
    }
    // Horizon: a span of periods that keeps the oracle cheap.
    let unit = match freq {
        "YEARLY" => 366 * 86_400,
        "MONTHLY" => 31 * 86_400,
        "WEEKLY" => 7 * 86_400,
        "DAILY" => 86_400,
        "HOURLY" => 3600,
        "MINUTELY" => 60,
        _ => 1,
    };
    let periods = match freq {
        "YEARLY" => 25,
        "MONTHLY" => 60,
        "WEEKLY" => 150,
        "DAILY" => 400,
        "HOURLY" => 200,
        "MINUTELY" => 1500,
        _ => 5000,
    };
    let mut span = (unit * interval * periods).min(60 * 366 * 86_400);
    // Sub-daily spans cover the transition near DTSTART (at most nine
    // hours after it) and keep the member count bounded.
    match freq {
        "HOURLY" => span = span.clamp(2 * 86_400, 9 * 86_400),
        "MINUTELY" => span = span.clamp(86_400, 4 * 86_400),
        "SECONDLY" => span = span.clamp(10 * 3600, 2 * 86_400),
        _ => {}
    }
    match rng.range(0, 9) {
        0..=3 => {
            parts.push(format!("COUNT={}", rng.range(1, 40)));
        }
        4..=6 => {
            let u = Civil(dtstart.0 + rng.range(0, span));
            let s = match kind {
                GenKind::Date => fmt_date(u),
                GenKind::Floating => fmt_dt(u),
                // UTC; for a zoned DTSTART the civil value is read as UTC,
                // which is fine for a random bound.
                _ => format!("{}Z", fmt_dt(u)),
            };
            parts.push(format!("UNTIL={s}"));
        }
        _ => {}
    }
    rng_shuffle(rng, &mut parts[1..]);
    let mut lines = vec![value_line("DTSTART", kind, tzid, &[dtstart])];
    if rng.pct(92) {
        lines.push(format!("RRULE:{}", parts.join(";")));
    }
    if rng.pct(30) {
        let v = some(rng, 3, |r| {
            let mut c = dtstart.0 + r.range(-2 * 86_400, span.min(60 * 86_400));
            if r.pct(60) {
                c -= c.rem_euclid(1800);
            }
            if kind == GenKind::Date {
                c -= c.rem_euclid(86_400);
            }
            Civil(c)
        });
        lines.push(value_line("RDATE", kind, tzid, &v));
    }
    Case {
        kind,
        tzid,
        freq,
        interval,
        lines,
        span,
    }
}

fn rng_shuffle<T>(rng: &mut Rng, v: &mut [T]) {
    for i in (1..v.len()).rev() {
        let j = rng.range(0, i as i64) as usize;
        v.swap(i, j);
    }
}
