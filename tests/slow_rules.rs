// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Time budget sweep (ADR-0010): no rule may take more than one second
//! for any access path. Rules are drawn from a fixed-seed generator that
//! favours the sub-daily shapes behind earlier termination bugs (large or
//! day-multiple INTERVALs, time filters that may be unreachable, and
//! day-level parts). The fuzz target `slow` checks the same budget on
//! fuzzer-chosen inputs.

mod common;
use std::time::{Duration, Instant};

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<'a>(&mut self, v: &[&'a str]) -> &'a str {
        v[self.below(v.len() as u64) as usize]
    }
}

fn subset(r: &mut Lcg, max: u64, k: u64) -> String {
    let n = 1 + r.below(k);
    (0..n)
        .map(|_| r.below(max).to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// One generated rule (DTSTART line and RRULE line).
fn rule(r: &mut Lcg) -> String {
    let freq = r.pick(&["SECONDLY", "MINUTELY", "HOURLY", "DAILY"]);
    let unit: u64 = match freq {
        "SECONDLY" => 1,
        "MINUTELY" => 60,
        "HOURLY" => 3600,
        _ => 86_400,
    };
    let interval = match r.below(4) {
        0 => 1 + r.below(10),
        1 => 1 + r.below(5000),
        // Whole days or weeks expressed in the FREQ unit.
        2 => (86_400 / unit) * (1 + r.below(14)),
        _ => (86_400 / unit) * 7 * (1 + r.below(4)),
    };
    let mut parts = vec![format!("FREQ={freq}"), format!("INTERVAL={interval}")];
    if r.below(2) == 0 {
        parts.push(format!("BYHOUR={}", subset(r, 24, 3)));
    }
    if r.below(2) == 0 {
        parts.push(format!("BYMINUTE={}", subset(r, 60, 3)));
    }
    if r.below(2) == 0 {
        parts.push(format!("BYSECOND={}", subset(r, 60, 3)));
    }
    match r.below(6) {
        0 => parts.push(format!("BYMONTHDAY={}", 1 + r.below(31))),
        1 => parts.push(format!(
            "BYDAY={}",
            r.pick(&["MO", "TU", "WE", "TH", "FR", "SA", "SU"])
        )),
        2 => parts.push(format!(
            "BYMONTH={};BYMONTHDAY={}",
            1 + r.below(12),
            28 + r.below(4)
        )),
        3 => parts.push(format!("BYYEARDAY={}", 1 + r.below(366))),
        _ => {}
    }
    if r.below(5) == 0 {
        parts.push(format!("BYSETPOS={}", 1 + r.below(3)));
    }
    let dt = format!(
        "2025{:02}{:02}T{:02}{:02}{:02}",
        1 + r.below(12),
        1 + r.below(28),
        r.below(24),
        r.below(60),
        r.below(60)
    );
    let start = if r.below(2) == 0 {
        format!("DTSTART;TZID=America/New_York:{dt}")
    } else {
        format!("DTSTART:{dt}")
    };
    format!("{start}\nRRULE:{}", parts.join(";"))
}

/// Run the forward, nth, between and contains paths; return the time.
fn time_rule(text: &str) -> Option<Duration> {
    let set = occur::sets::RecurrenceSet::parse(text).ok()?;
    let t = Instant::now();
    let _ = set.iter().ok()?.take(8).count();
    let _ = set.nth(20);
    let z = if matches!(set.dtstart(), occur::sets::Stamp::Floating(_)) {
        ""
    } else {
        "Z"
    };
    let lo = occur::sets::parse_dtstart(&format!("DTSTART:20260101T000000{z}")).ok()?;
    let hi = occur::sets::parse_dtstart(&format!("DTSTART:20260102T000000{z}")).ok()?;
    let _ = set.between(&lo, &hi);
    let _ = set.contains(&hi);
    Some(t.elapsed())
}

#[test]
fn no_generated_rule_exceeds_one_second() {
    // Debug builds are several times slower than release; the budget is
    // for release, so scale it here.
    let budget = if cfg!(debug_assertions) { 8_000 } else { 1_000 };
    let n: u64 = std::env::var("OCCUR_SLOW_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut r = Lcg(0x0cc0_2026);
    let mut slow = Vec::new();
    for _ in 0..n {
        let text = rule(&mut r);
        if let Some(d) = time_rule(&text)
            && d.as_millis() > budget
        {
            slow.push(format!("{d:?}: {}", text.replace('\n', " ")));
        }
    }
    assert!(slow.is_empty(), "rules over budget:\n{}", slow.join("\n"));
}

/// Rules the cursor finds empty (only DTSTART) must be empty for the
/// brute-force oracle too, over a horizon it can scan: 400 days for
/// HOURLY and MINUTELY, 3 days for SECONDLY. Guards the plan-time
/// emptiness proof against declaring a live rule empty.
#[test]
fn empty_verdicts_match_the_oracle() {
    use occur::__internal::Strategy;
    use occur::civil::DateTime;
    let n: u64 = std::env::var("OCCUR_EMPTY_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(400);
    let mut r = Lcg(0x5eed_0010);
    let mut checked = 0;
    for _ in 0..n {
        let text = rule(&mut r);
        let Ok(set) = occur::sets::RecurrenceSet::parse(&text) else {
            continue;
        };
        let fwd: Vec<_> = set.iter().unwrap().take(2).collect();
        if fwd.len() != 1 {
            continue;
        }
        let days = if text.contains("SECONDLY") {
            3
        } else if text.contains("DAILY") {
            2000
        } else {
            400
        };
        let h = DateTime::from_civil_seconds(set.dtstart().civil().civil_seconds() + days * 86_400);
        let o = set.expand(Strategy::Oracle, h, 2).unwrap();
        assert_eq!(
            o.len(),
            1,
            "oracle finds instances the cursor ruled out: {text}"
        );
        checked += 1;
    }
    eprintln!("empty verdicts checked against the oracle: {checked}");
    assert!(checked > 20, "only {checked} empty rules generated");
}
