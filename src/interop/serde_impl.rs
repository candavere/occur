// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `serde` support (the optional `serde` feature; ADR-0039, amended).
//!
//! Every type is one string, in the form Occur already prints and parses,
//! so a value reads the same in JSON, TOML or any other format:
//!
//! | Type | Form | Example |
//! |---|---|---|
//! | [`Rule`] | its `Display` (canonical RRULE value, no `RRULE:`) | `"FREQ=WEEKLY;COUNT=3;BYDAY=MO,FR"` |
//! | [`Freq`] | the FREQ value | `"MONTHLY"` |
//! | [`Weekday`] | the two-letter code | `"MO"` |
//! | [`ByDay`] | a BYDAY entry | `"-1FR"` |
//! | [`MonthId`] | an RFC 7529 month | `"5L"` |
//! | [`Date`] | `Display` | `"1997-09-02"` |
//! | [`DateTime`] | `Display` | `"1997-09-02T09:00:00"` |
//! | [`Stamp`] | a DTSTART value with its parameters | `"TZID=America/New_York:19970902T090000"` |
//!
//! Deserializing runs the same checks as parsing. A [`Stamp`] with a TZID
//! is looked up in the bundled tzdb, so only a zone that is the bundled
//! zone of its name can be serialized: a zone defined by a VTIMEZONE, or
//! read from a database passed with `Options::with_tzdb`, is refused, and
//! so is a year outside iCalendar's 0000..=9999.

use crate::calendar::MonthId;
use crate::civil::{Date, DateTime, Weekday};
use crate::rule::{ByDay, Freq, Rule};
use crate::tz::Zones;
use crate::value::{self, Stamp};
use alloc::format;
use alloc::string::{String, ToString};
use core::fmt;
use core::marker::PhantomData;
use serde::de::{self, Deserializer, Visitor};
use serde::ser::{self, Serializer};
use serde::{Deserialize, Serialize};

struct StrVisitor<T> {
    expecting: &'static str,
    parse: fn(&str) -> Result<T, String>,
    _t: PhantomData<T>,
}

impl<T> Visitor<'_> for StrVisitor<T> {
    type Value = T;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.expecting)
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<T, E> {
        (self.parse)(v).map_err(E::custom)
    }
}

fn de_str<'de, D: Deserializer<'de>, T>(
    d: D,
    expecting: &'static str,
    parse: fn(&str) -> Result<T, String>,
) -> Result<T, D::Error> {
    d.deserialize_str(StrVisitor {
        expecting,
        parse,
        _t: PhantomData,
    })
}

/// `Serialize` with `Display`, `Deserialize` with the given parser.
macro_rules! string_serde {
    ($t:ty, $expecting:literal, $parse:expr) => {
        impl Serialize for $t {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
        impl<'de> Deserialize<'de> for $t {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                de_str(d, $expecting, $parse)
            }
        }
    };
}

string_serde!(Rule, "an RRULE value such as \"FREQ=DAILY;COUNT=3\"", |s| {
    Rule::parse(s).map_err(|e| e.to_string())
});
string_serde!(
    ByDay,
    "a BYDAY entry such as \"MO\" or \"-1FR\"",
    parse_by_day
);
string_serde!(MonthId, "a month such as \"5\" or \"5L\"", |s| {
    MonthId::parse(s).ok_or_else(|| format!("invalid month '{s}'"))
});
string_serde!(Date, "a date such as \"1997-09-02\"", parse_date);
string_serde!(
    DateTime,
    "a date-time such as \"1997-09-02T09:00:00\"",
    parse_date_time
);

impl Serialize for Freq {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}
impl<'de> Deserialize<'de> for Freq {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_str(d, "a FREQ value such as \"DAILY\"", |s| {
            Freq::parse(s).ok_or_else(|| format!("invalid FREQ '{s}'"))
        })
    }
}

impl Serialize for Weekday {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}
impl<'de> Deserialize<'de> for Weekday {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_str(d, "a weekday code such as \"MO\"", |s| {
            Weekday::parse(s).ok_or_else(|| format!("invalid weekday '{s}'"))
        })
    }
}

impl Serialize for Stamp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let y = self.civil().date().year();
        if !(0..=9999).contains(&y) {
            return Err(ser::Error::custom(format!(
                "year {y} is outside iCalendar's 0000..=9999"
            )));
        }
        if let Stamp::Zoned(_, tz) = self {
            // Deserializing looks the TZID up in the bundled tzdb, so only a
            // zone that is that bundled zone round-trips. A VTIMEZONE zone
            // (named by its TZID) or one from another database is refused
            // rather than read back as a different zone.
            let name = tz.iana_name().unwrap_or("");
            if crate::tz::lookup(name).ok().as_ref() != Some(tz) {
                return Err(ser::Error::custom(format!(
                    "zone '{name}' is not the bundled IANA zone of that name"
                )));
            }
        }
        let line = value::content_line("DTSTART", self).map_err(ser::Error::custom)?;
        // `DTSTART:v` or `DTSTART;params:v`; keep what follows the name.
        s.serialize_str(&line["DTSTART".len() + 1..])
    }
}
impl<'de> Deserialize<'de> for Stamp {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_str(
            d,
            "a DTSTART value such as \"19970902T090000Z\" or \"VALUE=DATE:19970902\"",
            |s| {
                let line = if s.contains(':') {
                    format!("DTSTART;{s}")
                } else {
                    format!("DTSTART:{s}")
                };
                value::parse_single(&line, "DTSTART", &Zones::new()).map_err(|e| e.to_string())
            },
        )
    }
}

fn parse_by_day(s: &str) -> Result<ByDay, String> {
    let bad = || format!("invalid BYDAY entry '{s}'");
    if s.len() < 2 || !s.is_char_boundary(s.len() - 2) {
        return Err(bad());
    }
    let (n, wd) = s.split_at(s.len() - 2);
    let wd = Weekday::parse(wd).ok_or_else(bad)?;
    if n.is_empty() {
        return Ok(ByDay::every(wd));
    }
    let n: i16 = n.parse().map_err(|_| bad())?;
    ByDay::nth(n, wd).ok_or_else(bad)
}

/// `[-]YYYY-MM-DD` as `Date`'s `Display` writes it.
fn parse_date(s: &str) -> Result<Date, String> {
    let bad = || format!("invalid date '{s}'");
    if s.len() < 10 || !s.is_char_boundary(s.len() - 6) {
        return Err(bad());
    }
    let (y, md) = s.split_at(s.len() - 6);
    let b = md.as_bytes();
    let digits = |p: &[u8]| p.iter().all(u8::is_ascii_digit);
    let y_digits = y.strip_prefix('-').unwrap_or(y).as_bytes();
    if b[0] != b'-' || b[3] != b'-' || !digits(y_digits) || !digits(&b[1..3]) || !digits(&b[4..6]) {
        return Err(bad());
    }
    let y: i32 = y.parse().map_err(|_| bad())?;
    let m: u8 = md[1..3].parse().map_err(|_| bad())?;
    let d: u8 = md[4..6].parse().map_err(|_| bad())?;
    Date::new(y, m, d).ok_or_else(bad)
}

/// `<date>THH:MM:SS` as `DateTime`'s `Display` writes it.
fn parse_date_time(s: &str) -> Result<DateTime, String> {
    let bad = || format!("invalid date-time '{s}'");
    let (d, t) = s.split_once('T').ok_or_else(bad)?;
    let date = parse_date(d).map_err(|_| bad())?;
    let b = t.as_bytes();
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return Err(bad());
    }
    let num = |r: core::ops::Range<usize>| -> Result<u8, String> {
        let p = &t[r];
        if !p.bytes().all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        p.parse().map_err(|_| bad())
    };
    DateTime::new(date, num(0..2)?, num(3..5)?, num(6..8)?).ok_or_else(bad)
}
