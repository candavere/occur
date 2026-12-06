// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! [`Rule::to_text`]: an English description of an RRULE.
//!
//! English only. The wording is for people, not for parsing: it may change
//! in any release, and it is not a translation framework. It describes
//! every rule part (nothing is dropped), with numbers where a phrase would
//! be ambiguous (BYWEEKNO, BYSETPOS, RSCALE months).

use crate::civil::Weekday;
use crate::kernels::Skip;
use crate::rule::{ByDay, Freq, Rule, Until};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn weekday_name(d: Weekday) -> &'static str {
    match d {
        Weekday::Mo => "Monday",
        Weekday::Tu => "Tuesday",
        Weekday::We => "Wednesday",
        Weekday::Th => "Thursday",
        Weekday::Fr => "Friday",
        Weekday::Sa => "Saturday",
        Weekday::Su => "Sunday",
    }
}

/// `1st`, `2nd`, `3rd`, `11th`, `21st`.
fn ordinal(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// `1st`, `last`, `2nd to last`.
fn signed_ordinal(n: i64) -> String {
    let a = u32::try_from(n.unsigned_abs()).unwrap_or(u32::MAX);
    match n {
        -1 => "last".to_string(),
        n if n < 0 => format!("{} to last", ordinal(a)),
        _ => ordinal(a),
    }
}

/// Signed ordinals in reading order: positives ascending, then negatives
/// ending with `last` (`1st, 15th, 2nd to last and last`).
fn signed_ordinals<T: Copy + Into<i64>>(v: &[T]) -> Vec<String> {
    let mut n: Vec<i64> = v.iter().map(|x| (*x).into()).collect();
    n.sort_by_key(|x| (*x < 0, *x));
    n.into_iter().map(signed_ordinal).collect()
}

/// `a`, `a and b`, `a, b and c`.
fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn unit(freq: Freq) -> (&'static str, &'static str) {
    match freq {
        Freq::Secondly => ("second", "seconds"),
        Freq::Minutely => ("minute", "minutes"),
        Freq::Hourly => ("hour", "hours"),
        Freq::Daily => ("day", "days"),
        Freq::Weekly => ("week", "weeks"),
        Freq::Monthly => ("month", "months"),
        Freq::Yearly => ("year", "years"),
    }
}

fn by_day_text(d: &ByDay) -> String {
    match d.ordinal {
        None => weekday_name(d.weekday).to_string(),
        Some(n) => format!(
            "the {} {}",
            signed_ordinal(i64::from(n)),
            weekday_name(d.weekday)
        ),
    }
}

fn until_text(u: &Until) -> String {
    match u {
        Until::Date(d) => d.to_string(),
        Until::Floating(dt) => dt.to_string(),
        Until::Utc(dt) => format!("{dt}Z"),
    }
}

impl Rule {
    /// The rule in English, for display: `every 2 weeks on Tuesday and
    /// Thursday, 10 times`.
    ///
    /// English only, and not meant to be parsed: the wording may change in
    /// any release. Every rule part is described; BYWEEKNO, BYSETPOS and
    /// the months of an RSCALE calendar are given as numbers. The
    /// description is of the rule alone; DTSTART, which fills in parts the
    /// rule leaves out (ADR-0024), is not part of it.
    pub fn to_text(&self) -> String {
        let (one, many) = unit(self.freq);
        let mut out = if self.interval == 1 {
            format!("every {one}")
        } else {
            format!("every {} {many}", self.interval)
        };
        if let Some(r) = &self.rscale {
            out.push_str(&format!(" in the {} calendar", r.to_ascii_uppercase()));
        }
        if !self.by_month.is_empty() {
            let gregorian = self.rscale.is_none();
            let names: Vec<String> = self
                .by_month
                .iter()
                .map(|m| match (gregorian, m.leap) {
                    (true, false) => MONTHS
                        .get(usize::from(m.num).wrapping_sub(1))
                        .map_or_else(|| format!("month {}", m.num), |s| (*s).to_string()),
                    (_, true) => format!("leap month {}L", m.num),
                    (false, false) => format!("month {}", m.num),
                })
                .collect();
            out.push_str(&format!(" in {}", list(&names)));
        }
        if !self.by_week_no.is_empty() {
            let w: Vec<String> = self.by_week_no.iter().map(|n| n.to_string()).collect();
            let word = if w.len() == 1 { "week" } else { "weeks" };
            out.push_str(&format!(" in {word} {} of the year", list(&w)));
        }
        if !self.by_year_day.is_empty() {
            let d = signed_ordinals(&self.by_year_day);
            let word = if d.len() == 1 { "day" } else { "days" };
            out.push_str(&format!(" on the {} {word} of the year", list(&d)));
        }
        if !self.by_month_day.is_empty() {
            let d = signed_ordinals(&self.by_month_day);
            let word = if d.len() == 1 { "day" } else { "days" };
            out.push_str(&format!(" on the {} {word} of the month", list(&d)));
        }
        if !self.by_day.is_empty() {
            let d: Vec<String> = self.by_day.iter().map(by_day_text).collect();
            let scope = if self.by_day.iter().any(|d| d.ordinal.is_some()) {
                match self.freq {
                    Freq::Monthly => " of the month",
                    _ if !self.by_month.is_empty() => " of the month",
                    _ => " of the year",
                }
            } else {
                ""
            };
            out.push_str(&format!(" on {}{scope}", list(&d)));
        }
        let nums =
            |v: &[u8]| -> String { list(&v.iter().map(|n| n.to_string()).collect::<Vec<_>>()) };
        if !self.by_hour.is_empty() {
            let w = if self.by_hour.len() == 1 {
                "hour"
            } else {
                "hours"
            };
            out.push_str(&format!(" at {w} {}", nums(&self.by_hour)));
        }
        if !self.by_minute.is_empty() {
            let w = if self.by_minute.len() == 1 {
                "minute"
            } else {
                "minutes"
            };
            let lead = if self.by_hour.is_empty() { " at" } else { "," };
            out.push_str(&format!("{lead} {w} {}", nums(&self.by_minute)));
        }
        if !self.by_second.is_empty() {
            let w = if self.by_second.len() == 1 {
                "second"
            } else {
                "seconds"
            };
            let lead = if self.by_hour.is_empty() && self.by_minute.is_empty() {
                " at"
            } else {
                ","
            };
            out.push_str(&format!("{lead} {w} {}", nums(&self.by_second)));
        }
        if !self.by_set_pos.is_empty() {
            let p = signed_ordinals(&self.by_set_pos);
            out.push_str(&format!(
                ", keeping only the {} of each {one}'s matches",
                list(&p)
            ));
        }
        if self.wkst != Weekday::Mo {
            out.push_str(&format!(", weeks starting on {}", weekday_name(self.wkst)));
        }
        if let Some(skip) = self.skip {
            out.push_str(match skip {
                Skip::Omit => ", skipping dates the calendar does not have",
                Skip::Backward => ", moving dates the calendar does not have to the day before",
                Skip::Forward => ", moving dates the calendar does not have to the day after",
            });
        }
        match (self.count, &self.until) {
            (Some(1), _) => out.push_str(", once"),
            (Some(n), _) => out.push_str(&format!(", {n} times")),
            (None, Some(u)) => out.push_str(&format!(", until {}", until_text(u))),
            (None, None) => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::rule::Rule;

    fn t(s: &str) -> alloc::string::String {
        Rule::parse(s).unwrap().to_text()
    }

    #[test]
    fn english() {
        assert_eq!(t("FREQ=DAILY"), "every day");
        assert_eq!(
            t("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=10"),
            "every 2 weeks on Tuesday and Thursday, 10 times"
        );
        assert_eq!(
            t("FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20251231"),
            "every month on the last Friday of the month, until 2025-12-31"
        );
        assert_eq!(
            t("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1"),
            "every month on Monday, Tuesday, Wednesday, Thursday and Friday, \
             keeping only the last of each month's matches"
        );
        assert_eq!(
            t("FREQ=YEARLY;BYMONTH=1,3;BYMONTHDAY=1,-2;COUNT=1"),
            "every year in January and March on the 1st and 2nd to last days of the month, once"
        );
        assert_eq!(
            t("RSCALE=hebrew;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=8;SKIP=FORWARD"),
            "every year in the HEBREW calendar in leap month 5L on the 8th day of the month, \
             moving dates the calendar does not have to the day after"
        );
        assert_eq!(
            t("FREQ=HOURLY;BYHOUR=9,17;BYMINUTE=0,30;WKST=SU"),
            "every hour at hours 9 and 17, minutes 0 and 30, weeks starting on Sunday"
        );
        assert_eq!(
            t("FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO;UNTIL=20300101T000000Z"),
            "every year in week 20 of the year on Monday, until 2030-01-01T00:00:00Z"
        );
        assert_eq!(
            t("FREQ=YEARLY;BYYEARDAY=1,100,-1;BYDAY=11MO"),
            "every year on the 1st, 100th and last days of the year on the 11th Monday of the year"
        );
    }
}
