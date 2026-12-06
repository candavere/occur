// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `WeekPolicy` (owner decision of 2026-12-03 on ADR-0023): the default
//! keeps calendar-year YEARLY periods; the opt-in counts INTERVAL with
//! BYWEEKNO in week-numbering years, as libical and Ical.Net do. Checked on
//! the six shipmonk corpus cases that need it, against a brute force written
//! here from the rule's text, against the crate's own oracle strategy, and
//! across every access path (the closed forms are off under the policy).

use occur::__internal::Strategy;
use occur::civil::DateTime;
use occur::options::{Compat, Options, WeekPolicy};
use occur::query::Nth;
use occur::sets::{RecurrenceSet, Stamp};

fn week_years() -> Options {
    Options::default().with_compat(Compat::strict().with_week(WeekPolicy::WeekNumberingYear))
}

fn list(text: &str, opts: &Options, n: usize) -> Vec<String> {
    RecurrenceSet::parse_with(text, opts)
        .unwrap()
        .iter()
        .unwrap()
        .take(n)
        .map(|o| o.to_string())
        .collect()
}

/// The six corpus cases "INTERVAL with BYWEEKNO counted in ISO
/// week-years" (shipmonk/rrule corpus: ical.net-002, -003, -005 and
/// libical-149, -150, -152; each libical case repeats an Ical.Net one).
const CORPUS: [(&str, &str, &[&str]); 3] = [
    (
        "ical.net-002 / libical-149",
        "DTSTART:20100102T000000\nRRULE:FREQ=YEARLY;BYWEEKNO=53;BYDAY=TU,SA;INTERVAL=6;UNTIL=20170101T000000",
        &[
            "2010-01-02T00:00:00",
            "2015-12-29T00:00:00",
            "2016-01-02T00:00:00",
        ],
    ),
    (
        "ical.net-003 / libical-150",
        "DTSTART:20100102T000000\nRRULE:FREQ=YEARLY;BYWEEKNO=53;BYDAY=TU,SA;INTERVAL=5;UNTIL=20170101T000000",
        &["2010-01-02T00:00:00"],
    ),
    (
        "ical.net-005 / libical-152",
        "DTSTART;VALUE=DATE:20241231\nRRULE:FREQ=YEARLY;BYWEEKNO=1;BYDAY=MO,TU;INTERVAL=3;UNTIL=20320101",
        &[
            "2024-12-31",
            "2028-01-03",
            "2028-01-04",
            "2030-12-30",
            "2030-12-31",
        ],
    ),
];

#[test]
fn corpus_cases_pass_under_the_policy_and_the_libical_preset() {
    let libical = Options::default().with_compat(Compat::libical());
    for (id, text, want) in CORPUS {
        assert_eq!(list(text, &week_years(), 50), want.to_vec(), "{id}");
        assert_eq!(list(text, &libical, 50), want.to_vec(), "{id} libical");
        // The default (ADR-0023, decided) is unchanged and differs here.
        assert_ne!(list(text, &Options::default(), 50), want.to_vec(), "{id}");
    }
    assert_eq!(Compat::libical().week(), WeekPolicy::WeekNumberingYear);
    for name in Compat::NAMES {
        let c = Compat::from_name(name).unwrap();
        if name != "libical" {
            assert_eq!(c.week(), WeekPolicy::CalendarYear, "{name}");
        }
    }
    assert_eq!(Compat::default().week(), WeekPolicy::CalendarYear);
}

#[test]
fn only_rules_with_byweekno_change() {
    for rule in [
        "FREQ=YEARLY;INTERVAL=3;COUNT=8",
        "FREQ=YEARLY;BYMONTH=12;BYDAY=MO;INTERVAL=2;COUNT=12",
        "FREQ=YEARLY;BYYEARDAY=1,-1;INTERVAL=4;COUNT=8",
        "FREQ=MONTHLY;INTERVAL=5;BYDAY=-1FR;COUNT=8",
        "FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,SU;WKST=SU;COUNT=8",
    ] {
        let text = format!("DTSTART:20241230T090000\nRRULE:{rule}");
        assert_eq!(
            list(&text, &week_years(), 20),
            list(&text, &Options::default(), 20),
            "{rule}"
        );
        let a = RecurrenceSet::parse_with(&text, &week_years()).unwrap();
        let b = RecurrenceSet::parse(&text).unwrap();
        assert_eq!(a.access_form(), b.access_form(), "{rule}");
    }
}

#[test]
fn closed_forms_are_off_under_the_policy() {
    let text = "DTSTART:20100102T000000\nRRULE:FREQ=YEARLY;BYWEEKNO=53;BYDAY=TU,SA;INTERVAL=6";
    let default = RecurrenceSet::parse(text).unwrap();
    assert!(default.access_form().is_some(), "the default has a form");
    let policy = RecurrenceSet::parse_with(text, &week_years()).unwrap();
    assert_eq!(policy.access_form(), None);
    let with_exdate = format!("{text}\nEXDATE:20151229T000000");
    let policy = RecurrenceSet::parse_with(&with_exdate, &week_years()).unwrap();
    assert_eq!(policy.access_form(), None);
}

// ---- brute force --------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Monday = 0.
fn weekday(z: i64) -> i64 {
    (z + 3).rem_euclid(7)
}

/// Day 1 of week 1 of week-year `y`: walk forward from 29 December of the
/// year before to the first WKST day that leaves at least four days of the
/// week in `y`.
fn week1(y: i64, wkst: i64) -> i64 {
    let mut z = days_from_civil(y - 1, 12, 29);
    while weekday(z) != wkst {
        z += 1;
    }
    if z - days_from_civil(y, 1, 1) > 3 {
        z -= 7;
    }
    z
}

const WD: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

struct Case {
    start: i64,
    interval: i64,
    wkst: i64,
    weeks: Vec<i64>,
    days: Vec<i64>,
    months: Vec<i64>,
    set_pos: Vec<i64>,
    count: usize,
}

impl Case {
    fn text(&self) -> String {
        let (y, m, d) = civil_from_days(self.start);
        let join = |v: &[i64]| {
            v.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut r = format!(
            "DTSTART:{y:04}{m:02}{d:02}T090000\nRRULE:FREQ=YEARLY;INTERVAL={};WKST={};BYWEEKNO={}",
            self.interval,
            WD[self.wkst as usize],
            join(&self.weeks)
        );
        if !self.days.is_empty() {
            let d: Vec<&str> = self.days.iter().map(|&x| WD[x as usize]).collect();
            r += &format!(";BYDAY={}", d.join(","));
        }
        if !self.months.is_empty() {
            r += &format!(";BYMONTH={}", join(&self.months));
        }
        if !self.set_pos.is_empty() {
            r += &format!(";BYSETPOS={}", join(&self.set_pos));
        }
        r + &format!(";COUNT={}", self.count)
    }

    /// The members whose day is before week-year `wy0 + 40 x INTERVAL`,
    /// and that bound, as day numbers. DTSTART is the first member and
    /// counts (ADR-0009).
    fn brute(&self) -> (Vec<i64>, i64) {
        let (sy, _, _) = civil_from_days(self.start);
        let wy0 = (sy - 1..=sy + 1)
            .rev()
            .find(|&y| week1(y, self.wkst) <= self.start)
            .unwrap();
        let mut out = vec![self.start];
        let end = week1(wy0 + 40 * self.interval, self.wkst);
        let mut wy = wy0;
        while week1(wy, self.wkst) < end {
            let (lo, hi) = (week1(wy, self.wkst), week1(wy + 1, self.wkst));
            let nw = (hi - lo) / 7;
            let period: Vec<i64> = (lo..hi)
                .filter(|&z| {
                    let wn = (z - lo) / 7 + 1;
                    let (_, m, _) = civil_from_days(z);
                    self.weeks
                        .iter()
                        .any(|&n| if n > 0 { n == wn } else { nw + 1 + n == wn })
                        && (self.days.is_empty() || self.days.contains(&weekday(z)))
                        && (self.months.is_empty() || self.months.contains(&m))
                })
                .collect();
            let mut picked: Vec<i64> = if self.set_pos.is_empty() {
                period
            } else {
                let n = period.len() as i64;
                let mut v: Vec<i64> = self
                    .set_pos
                    .iter()
                    .filter_map(|&p| {
                        let i = if p > 0 { p - 1 } else { n + p };
                        (0..n).contains(&i).then(|| period[i as usize])
                    })
                    .collect();
                v.sort();
                v.dedup();
                v
            };
            picked.retain(|&z| z > self.start);
            out.extend(picked);
            wy += self.interval;
        }
        out.truncate(self.count);
        (out, end)
    }
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: u64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n) as i64
    }
    fn pick(&mut self, from: &[i64], max: u64) -> Vec<i64> {
        let k = self.next(max) as usize;
        let mut v: Vec<i64> = (0..k)
            .map(|_| from[self.next(from.len() as u64) as usize])
            .collect();
        v.sort();
        v.dedup();
        v
    }
}

fn day_string(z: i64) -> String {
    let (y, m, d) = civil_from_days(z);
    format!("{y:04}-{m:02}-{d:02}T09:00:00")
}

/// Seeded rules against the brute force above, the crate's oracle strategy
/// and every access path. The DTSTARTs cluster around the turn of the year,
/// where the week-year and the calendar year differ.
#[test]
fn seeded_cases_agree_with_brute_force_and_every_access_path() {
    let mut g = Lcg(0x5eed_2023);
    let mut checked = 0;
    let mut differ = 0;
    for _ in 0..300 {
        let year = 1996 + g.next(40);
        let start = match g.next(3) {
            0 => days_from_civil(year, 12, 24) + g.next(14),
            1 => days_from_civil(year, 1, 1) + g.next(365),
            _ => days_from_civil(year, 6, 1) + g.next(30),
        };
        let mut weeks = g.pick(&[1, 2, 3, 26, 51, 52, 53, -1, -2, -53], 3);
        if weeks.is_empty() {
            weeks.push(1);
        }
        let c = Case {
            start,
            interval: 1 + g.next(6),
            wkst: [0, 0, 0, 6, 3][g.next(5) as usize],
            weeks,
            days: g.pick(&[0, 1, 2, 3, 4, 5, 6], 4),
            months: if g.next(4) == 0 {
                g.pick(&[1, 6, 12], 3)
            } else {
                vec![]
            },
            set_pos: if g.next(4) == 0 {
                g.pick(&[1, 2, -1, -3], 3)
            } else {
                vec![]
            },
            count: 1 + g.next(20) as usize,
        };
        let text = c.text();
        let (want, end) = c.brute();
        let want: Vec<String> = want.iter().map(|&z| day_string(z)).collect();
        let set = RecurrenceSet::parse_with(&text, &week_years()).unwrap();
        let end_key = end * 86_400;
        let got: Vec<occur::Occurrence> = set
            .iter()
            .unwrap()
            .take_while(|o| o.key() < end_key)
            .take(c.count)
            .collect();
        let got_s: Vec<String> = got.iter().map(|o| o.to_string()).collect();
        assert_eq!(got_s, want, "{text}");
        if list(&text, &Options::default(), c.count) != got_s {
            differ += 1;
        }
        // The crate's oracle strategy, written separately from the cursor.
        let h = DateTime::from_civil_seconds(end_key - 1);
        let o: Vec<String> = set
            .expand(Strategy::Oracle, h, got.len())
            .unwrap()
            .iter()
            .map(|o| o.to_string())
            .collect();
        assert_eq!(o, got_s, "oracle {text}");
        // Every access path, with the closed forms off.
        assert_eq!(set.access_form(), None, "{text}");
        for (i, x) in got.iter().enumerate() {
            assert_eq!(
                set.nth(i as u64).unwrap().as_ref(),
                Some(x),
                "{text} nth {i}"
            );
            assert!(matches!(set.nth_or_end(i as u64).unwrap(), Nth::Instance(ref y) if y == x));
            let stamp = Stamp::Floating(DateTime::from_civil_seconds(x.key()));
            assert!(set.contains(&stamp).unwrap(), "{text} contains {x}");
        }
        let keys: Vec<i64> = got.iter().map(|o| o.key()).collect();
        if got.len() > 2 {
            let (lo, hi) = (keys[1], keys[keys.len() - 1]);
            let b: Vec<i64> = set
                .between_keys(lo, hi)
                .unwrap()
                .iter()
                .map(|o| o.key())
                .collect();
            assert_eq!(b, keys[1..keys.len() - 1].to_vec(), "{text} between");
            assert_eq!(set.between_keys_fast(lo, hi).unwrap(), b);
        }
        if got.len() == c.count {
            let mut rev: Vec<i64> = set.iter_rev().unwrap().map(|o| o.key()).collect();
            rev.reverse();
            assert_eq!(rev, keys, "{text} rev");
        }
        checked += 1;
    }
    assert_eq!(checked, 300);
    eprintln!("{differ} of 300 seeded rules differ from the default");
    // The policy is not a no-op on these rules.
    assert!(differ > 20, "{differ} of 300 differ from the default");
}
