// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The shared rule set, query helpers and correctness check for the
//! Occur-vs-rrule benchmark (ADR-0019). Both libraries get the same content
//! lines and are compared on Unix seconds (on the wall clock, as if UTC, for
//! floating rows), so a disagreement is about the instant, not the
//! formatting.
//!
//! Nothing here measures time. The timing harnesses are
//! `benches/vs_rrule.rs` (criterion) and `src/ab.rs` (interleaved A/B
//! sampling with an A/A noise gate); both run [`check`] first and refuse to
//! time anything when it fails.

use occur::sets::RecurrenceSet;

pub mod stats;

/// One benchmark case: a name, the content lines, how many instances the
/// listing query takes, and whether DTSTART is floating.
pub struct Case {
    pub name: &'static str,
    pub text: &'static str,
    pub take: usize,
    /// A floating DTSTART: rrule reads it in the machine's local zone, so
    /// both sides are compared on the wall clock (seconds as if UTC).
    pub floating: bool,
}

/// The cases. Indexes 0 to 4 are the rows of the first harness and keep
/// their positions; 5 to 7 are the floating and UTC rows (build step 5).
pub const CASES: &[Case] = &[
    Case {
        name: "daily",
        text: "DTSTART;TZID=America/New_York:20260101T090000\nRRULE:FREQ=DAILY",
        take: 1000,
        floating: false,
    },
    Case {
        name: "weekly BYDAY",
        text: "DTSTART;TZID=America/New_York:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
        take: 1000,
        floating: false,
    },
    Case {
        name: "monthly BYSETPOS",
        text: "DTSTART;TZID=America/New_York:20260130T170000\n\
               RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1",
        take: 500,
        floating: false,
    },
    Case {
        name: "yearly BYWEEKNO",
        text: "DTSTART;TZID=America/New_York:20260511T090000\nRRULE:FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO",
        take: 200,
        floating: false,
    },
    Case {
        name: "zoned DST-crossing hourly",
        text: "DTSTART;TZID=America/New_York:20260307T000000\nRRULE:FREQ=HOURLY",
        take: 1000,
        floating: false,
    },
    Case {
        name: "daily floating",
        text: "DTSTART:20260101T090000\nRRULE:FREQ=DAILY",
        take: 1000,
        floating: true,
    },
    Case {
        name: "daily UTC",
        text: "DTSTART:20260101T140000Z\nRRULE:FREQ=DAILY",
        take: 1000,
        floating: false,
    },
    Case {
        name: "hourly UTC",
        text: "DTSTART:20260307T050000Z\nRRULE:FREQ=HOURLY",
        take: 1000,
        floating: false,
    },
];

/// `nth` queries: the case index and the 0-based index asked for. The
/// MONTHLY BYSETPOS=-1 and YEARLY BYWEEKNO rows (build step 5) ask for an
/// instance before 2100 (2042-09 and 2076-05), since rrule's time-zone data
/// has no New York transition after 2099 (docs/benchmark-rrule.md).
pub const NTH: &[(usize, usize)] = &[(0, 10_000), (1, 5_000), (2, 200), (3, 50)];

/// `between` queries: the case index and a window [lo, hi) in Unix seconds.
pub const BETWEEN: &[(usize, i64, i64)] = &[
    // daily, March 2030 (New York): 2030-03-01T05:00:00Z to 2030-04-01T04:00:00Z
    (0, 1_898_571_600, 1_901_246_400),
    // hourly, one UTC day in 2027: 2027-11-07T00:00:00Z to 2027-11-08T00:00:00Z
    (4, 1_825_545_600, 1_825_632_000),
    // monthly BYSETPOS=-1, the UTC year 2040: 2040-01-01T00:00:00Z to 2041-01-01T00:00:00Z
    (2, 2_208_988_800, 2_240_611_200),
    // yearly BYWEEKNO, 2050 to 2059 (UTC): 2050-01-01T00:00:00Z to 2060-01-01T00:00:00Z
    (3, 2_524_608_000, 2_840_140_800),
    // daily UTC, the same March 2030 window as row 0
    (6, 1_898_571_600, 1_901_246_400),
    // hourly UTC, the same UTC day as row 1
    (7, 1_825_545_600, 1_825_632_000),
];

/// Cold-start rows: parse the content lines and take this many instances,
/// for every case (build step 5).
pub const COLD_TAKE: usize = 10;

pub fn occur_set(text: &str) -> RecurrenceSet {
    RecurrenceSet::parse(text).expect("occur parses every case")
}

pub fn rrule_set(text: &str) -> rrule::RRuleSet {
    text.parse().expect("rrule parses every case")
}

/// rrule's value as compared: the instant, or for a floating case the wall
/// clock as if it were UTC.
fn rrule_secs(d: &chrono::DateTime<rrule::Tz>, floating: bool) -> i64 {
    if floating {
        d.naive_local().and_utc().timestamp()
    } else {
        d.timestamp()
    }
}

pub fn occur_list(set: &RecurrenceSet, n: usize) -> Vec<i64> {
    set.iter().expect("iter").take(n).map(|o| o.key()).collect()
}

pub fn rrule_list(set: &rrule::RRuleSet, n: usize, floating: bool) -> Vec<i64> {
    set.into_iter()
        .take(n)
        .map(|d| rrule_secs(&d, floating))
        .collect()
}

pub fn occur_nth(set: &RecurrenceSet, n: usize) -> Option<i64> {
    let n = u64::try_from(n).expect("index fits u64");
    set.nth(n).expect("nth").map(|o| o.key())
}

pub fn rrule_nth(set: &rrule::RRuleSet, n: usize, floating: bool) -> Option<i64> {
    set.into_iter().nth(n).map(|d| rrule_secs(&d, floating))
}

pub fn occur_between(set: &RecurrenceSet, lo: i64, hi: i64) -> Vec<i64> {
    set.between_keys(lo, hi)
        .expect("between")
        .iter()
        .map(|o| o.key())
        .collect()
}

/// rrule's iterator from DTSTART, cut to the window (its documented way to
/// query an unbounded rule).
pub fn rrule_between(set: &rrule::RRuleSet, lo: i64, hi: i64) -> Vec<i64> {
    set.into_iter()
        .map(|d| d.timestamp())
        .skip_while(|&t| t < lo)
        .take_while(|&t| t < hi)
        .collect()
}

/// rrule's documented range API: `after(lo)` and `before(hi - 1 s)` are
/// both inclusive (`is_in_range` in its core/utils.rs), so on whole-second
/// instants this is the window [lo, hi). Takes the set by value; a timing
/// harness clones it outside the timed part.
pub fn rrule_between_range(set: rrule::RRuleSet, lo: i64, hi: i64) -> Vec<i64> {
    let at = |t: i64| {
        chrono::DateTime::from_timestamp(t, 0)
            .expect("in range")
            .with_timezone(&rrule::Tz::UTC)
    };
    set.after(at(lo))
        .before(at(hi - 1))
        .all_unchecked()
        .into_iter()
        .map(|d| d.timestamp())
        .collect()
}

/// Cold start: parse, then the first [`COLD_TAKE`] instances.
pub fn occur_cold(text: &str) -> Vec<i64> {
    occur_list(&occur_set(text), COLD_TAKE)
}

pub fn rrule_cold(text: &str, floating: bool) -> Vec<i64> {
    rrule_list(&rrule_set(text), COLD_TAKE, floating)
}

/// The bundled tz database versions: Occur's (jiff-tzdb) and rrule's
/// (chrono-tz).
pub fn tzdb_versions() -> (&'static str, &'static str) {
    (occur::tz::tzdb_version(), chrono_tz::IANA_TZDB_VERSION)
}

/// The versions the declared differences were recorded with.
pub const PINNED_TZDB: (&str, &str) = ("2026f", "2025b");

/// A known, explained difference between the two libraries' answers. The
/// check accepts it only when it reproduces exactly.
pub struct Declared {
    pub query: &'static str,
    pub positions: usize,
    pub first: usize,
    pub occur: i64,
    pub rrule: i64,
    pub why: &'static str,
}

pub const DECLARED: &[Declared] = &[
    Declared {
        query: "list yearly BYWEEKNO (200)",
        positions: 126,
        first: 74,
        occur: 4_114_242_000,
        rrule: 4_114_245_600,
        why: "rrule's chrono-tz data has no America/New_York transition after \
              2099-11-01 and stays on EST (docs/benchmark-rrule.md)",
    },
    Declared {
        query: "list zoned DST-crossing hourly (1000)",
        positions: 973,
        first: 27,
        occur: 1_772_956_800,
        rrule: 1_772_953_200,
        why: "rrule returns the 07:00 UTC instant of 2026-03-08 twice; Occur \
              returns it once (docs/benchmark-rrule.md)",
    },
];

/// One query's outcome in the correctness check.
pub struct Outcome {
    pub query: String,
    pub occur: Vec<i64>,
    pub rrule: Vec<i64>,
}

impl Outcome {
    pub fn agrees(&self) -> bool {
        self.occur == self.rrule
    }
    /// (positions that differ, first differing index) over the common
    /// prefix; a length difference counts as one more position.
    pub fn diff(&self) -> (usize, Option<usize>) {
        let n = self
            .occur
            .iter()
            .zip(&self.rrule)
            .filter(|(a, b)| a != b)
            .count();
        let first = self.occur.iter().zip(&self.rrule).position(|(a, b)| a != b);
        let len = usize::from(self.occur.len() != self.rrule.len());
        (
            n + len,
            first.or(if len == 1 {
                Some(self.occur.len().min(self.rrule.len()))
            } else {
                None
            }),
        )
    }
}

/// Every query of the benchmark on both libraries, in a fixed order.
pub fn outcomes() -> Vec<Outcome> {
    let mut out = Vec::new();
    for c in CASES {
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        out.push(Outcome {
            query: format!("list {} ({})", c.name, c.take),
            occur: occur_list(&o, c.take),
            rrule: rrule_list(&r, c.take, c.floating),
        });
    }
    for &(i, n) in NTH {
        let c = &CASES[i];
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        out.push(Outcome {
            query: format!("nth {} [{n}]", c.name),
            occur: occur_nth(&o, n).into_iter().collect(),
            rrule: rrule_nth(&r, n, c.floating).into_iter().collect(),
        });
    }
    for &(i, lo, hi) in BETWEEN {
        let c = &CASES[i];
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        out.push(Outcome {
            query: format!("between {} [{lo}, {hi})", c.name),
            occur: occur_between(&o, lo, hi),
            rrule: rrule_between(&r, lo, hi),
        });
        out.push(Outcome {
            query: format!("between-range {} [{lo}, {hi})", c.name),
            occur: occur_between(&o, lo, hi),
            rrule: rrule_between_range(r.clone(), lo, hi),
        });
    }
    for c in CASES {
        out.push(Outcome {
            query: format!("cold {} ({COLD_TAKE})", c.name),
            occur: occur_cold(c.text),
            rrule: rrule_cold(c.text, c.floating),
        });
    }
    out
}

/// The verdict of the correctness check.
#[derive(Debug, Default)]
pub struct Check {
    /// Queries whose answers differ and match no declared difference, or
    /// match its query but not its shape.
    pub undeclared: Vec<String>,
    /// Declared differences that no longer reproduce (the query agrees or
    /// is gone).
    pub vanished: Vec<String>,
    /// Whether the tz database versions are the pinned ones.
    pub tzdb_pinned: bool,
    /// The report, one line per query, as `compare` prints it.
    pub lines: Vec<String>,
}

impl Check {
    /// `compare` exits non-zero when this is false. Without `strict`, any
    /// difference that is not declared fails. With `strict`, so does a
    /// declared difference that vanished and a tz database version other
    /// than the pinned ones.
    pub fn passed(&self, strict: bool) -> bool {
        self.undeclared.is_empty() && (!strict || (self.vanished.is_empty() && self.tzdb_pinned))
    }
}

/// Unix seconds as an RFC 3339 UTC string, for the report.
fn utc(t: i64) -> String {
    occur::jiff::Timestamp::from_second(t).map_or_else(|_| t.to_string(), |x| x.to_string())
}

/// Runs every query on both libraries and compares the answers with the
/// declared differences.
pub fn check() -> Check {
    let mut ck = Check {
        tzdb_pinned: tzdb_versions() == PINNED_TZDB,
        ..Check::default()
    };
    let all = outcomes();
    for o in &all {
        if o.agrees() {
            ck.lines
                .push(format!("agree   {}: {} values", o.query, o.occur.len()));
            continue;
        }
        let (n, first) = o.diff();
        ck.lines.push(format!(
            "DIFFER  {}: occur {} values, rrule {} values, {n} positions differ, first at {:?}",
            o.query,
            o.occur.len(),
            o.rrule.len(),
            first
        ));
        let at = first.filter(|&i| i < o.occur.len() && i < o.rrule.len());
        if let Some(i) = at {
            ck.lines.push(format!(
                "        occur {} ({}), rrule {} ({})",
                o.occur[i],
                utc(o.occur[i]),
                o.rrule[i],
                utc(o.rrule[i])
            ));
        }
        let declared = DECLARED.iter().find(|d| d.query == o.query).filter(|d| {
            o.occur.len() == o.rrule.len()
                && n == d.positions
                && first == Some(d.first)
                && at.map(|i| (o.occur[i], o.rrule[i])) == Some((d.occur, d.rrule))
        });
        match declared {
            Some(d) => ck.lines.push(format!("        declared: {}", d.why)),
            None => ck.undeclared.push(o.query.clone()),
        }
    }
    for d in DECLARED {
        if !all.iter().any(|o| o.query == d.query && !o.agrees()) {
            ck.vanished.push(d.query.to_string());
        }
    }
    let (ours, theirs) = tzdb_versions();
    ck.lines.push(format!(
        "tzdb: occur (jiff-tzdb) {ours}, rrule (chrono-tz) {theirs}; pinned {} and {}",
        PINNED_TZDB.0, PINNED_TZDB.1
    ));
    ck.lines.push(format!(
        "{} queries, {} differ ({} declared), {} undeclared, {} declared vanished",
        all.len(),
        all.iter().filter(|o| !o.agrees()).count(),
        all.iter().filter(|o| !o.agrees()).count() - ck.undeclared.len(),
        ck.undeclared.len(),
        ck.vanished.len()
    ));
    ck
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `compare` exits non-zero on an undeclared difference in both modes,
    /// and `--strict` also on a vanished declared difference or another
    /// tz database version.
    #[test]
    fn the_exit_rule() {
        let ok = Check {
            tzdb_pinned: true,
            ..Check::default()
        };
        assert!(ok.passed(false) && ok.passed(true));
        let undeclared = Check {
            undeclared: vec!["list x (1)".into()],
            tzdb_pinned: true,
            ..Check::default()
        };
        assert!(!undeclared.passed(false) && !undeclared.passed(true));
        let vanished = Check {
            vanished: vec!["list y (1)".into()],
            tzdb_pinned: true,
            ..Check::default()
        };
        assert!(vanished.passed(false) && !vanished.passed(true));
        let other_tzdb = Check::default();
        assert!(other_tzdb.passed(false) && !other_tzdb.passed(true));
    }

    /// The correctness check on this tree: every difference is a declared
    /// one, reproduced exactly (no timing).
    #[test]
    fn this_tree_passes_the_strict_check() {
        let ck = check();
        assert!(ck.passed(true), "{:#?}", ck.lines);
        assert_eq!(outcomes().len(), 32);
    }

    #[test]
    fn the_range_arm_is_the_half_open_window() {
        let c = &CASES[0];
        let (o, r) = (occur_set(c.text), rrule_set(c.text));
        let (lo, hi) = (BETWEEN[0].1, BETWEEN[0].2);
        let got = rrule_between_range(r, lo, hi);
        assert_eq!(got, occur_between(&o, lo, hi));
        assert!(got.iter().all(|&t| lo <= t && t < hi));
    }
}
