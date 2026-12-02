// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! jCal RECUR codec (RFC 7265 §3.6.10, RFC 7529 §9). ADR-0039.
//!
//! RFC 7265 §3.6.10: "The key specifies the name of the rule part and MUST
//! be converted to lowercase." "The value of the "freq" and "wkst" rule
//! parts MUST be a string as specified in [RFC5545], with case preserved."
//! Multi-valued numeric parts use an array; "Single-valued rule parts can
//! be represented by either using a single number value, omitting the
//! array completely, or using an array with one number element. A jCal
//! parser MUST be able to understand both data types." RFC 7529 §9: a
//! BYMONTH value with the "L" suffix "MUST" be a JSON string, a plain one a
//! JSON number.

use super::{PartKind, RecurParts, part_kind, until_from_iso, until_to_iso};
use crate::error::Error;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// A minimal JSON value (enough for jCal RECUR objects).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Arr(Vec<Json>),
    /// Members in document order.
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(s: &str) -> Result<Json, Error> {
        let mut p = Parser {
            b: s.as_bytes(),
            i: 0,
        };
        let v = p.value(0)?;
        p.ws();
        if p.i != p.b.len() {
            return Err(Error::value("trailing characters after JSON value"));
        }
        Ok(v)
    }

    pub fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Int(n) => out.push_str(&n.to_string()),
            Json::Str(s) => {
                out.push('"');
                for c in s.chars() {
                    match c {
                        '"' => out.push_str("\\\""),
                        '\\' => out.push_str("\\\\"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\t' => out.push_str("\\t"),
                        c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                        c => out.push(c),
                    }
                }
                out.push('"');
            }
            Json::Arr(v) => {
                out.push('[');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    x.write(out);
                }
                out.push(']');
            }
            Json::Obj(m) => {
                out.push('{');
                for (i, (k, x)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    Json::Str(k.clone()).write(out);
                    out.push(':');
                    x.write(out);
                }
                out.push('}');
            }
        }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn err(&self, what: &str) -> Error {
        Error::value(format!("JSON: {what} at byte {}", self.i))
    }
    fn lit(&mut self, s: &str, v: Json) -> Result<Json, Error> {
        if self.b[self.i..].starts_with(s.as_bytes()) {
            self.i += s.len();
            Ok(v)
        } else {
            Err(self.err("bad literal"))
        }
    }
    fn value(&mut self, depth: u32) -> Result<Json, Error> {
        if depth > 32 {
            return Err(self.err("nesting too deep"));
        }
        self.ws();
        match self.b.get(self.i) {
            None => Err(self.err("unexpected end")),
            Some(b'n') => self.lit("null", Json::Null),
            Some(b't') => self.lit("true", Json::Bool(true)),
            Some(b'f') => self.lit("false", Json::Bool(false)),
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b'[') => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(v));
                }
                loop {
                    v.push(self.value(depth + 1)?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(v));
                        }
                        _ => return Err(self.err("expected ',' or ']'")),
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut m = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(m));
                }
                loop {
                    self.ws();
                    if self.b.get(self.i) != Some(&b'"') {
                        return Err(self.err("expected key"));
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return Err(self.err("expected ':'"));
                    }
                    self.i += 1;
                    m.push((k, self.value(depth + 1)?));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(m));
                        }
                        _ => return Err(self.err("expected ',' or '}'")),
                    }
                }
            }
            Some(c) if *c == b'-' || c.is_ascii_digit() => {
                let st = self.i;
                if self.b[self.i] == b'-' {
                    self.i += 1;
                }
                while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                    self.i += 1;
                }
                if matches!(self.b.get(self.i), Some(b'.' | b'e' | b'E')) {
                    return Err(self.err("non-integer number"));
                }
                let s = core::str::from_utf8(&self.b[st..self.i]).map_err(|_| self.err("utf8"))?;
                s.parse().map(Json::Int).map_err(|_| self.err("bad number"))
            }
            Some(_) => Err(self.err("unexpected character")),
        }
    }
    fn string(&mut self) -> Result<String, Error> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = *self
                .b
                .get(self.i)
                .ok_or_else(|| self.err("unterminated string"))?;
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or_else(|| self.err("bad escape"))?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let h = self
                                .b
                                .get(self.i..self.i + 4)
                                .ok_or_else(|| self.err("bad \\u"))?;
                            let h = core::str::from_utf8(h).map_err(|_| self.err("bad \\u"))?;
                            let n = u32::from_str_radix(h, 16).map_err(|_| self.err("bad \\u"))?;
                            self.i += 4;
                            out.push(
                                char::from_u32(n).ok_or_else(|| self.err("surrogate in \\u"))?,
                            );
                        }
                        _ => return Err(self.err("bad escape")),
                    }
                }
                c if c < 0x20 => return Err(self.err("control character in string")),
                _ => {
                    // Copy one UTF-8 sequence.
                    let st = self.i - 1;
                    let len = match c {
                        0x00..=0x7f => 1,
                        0xc0..=0xdf => 2,
                        0xe0..=0xef => 3,
                        _ => 4,
                    };
                    let seq = self
                        .b
                        .get(st..st + len)
                        .ok_or_else(|| self.err("bad utf8"))?;
                    out.push_str(core::str::from_utf8(seq).map_err(|_| self.err("bad utf8"))?);
                    self.i = st + len;
                }
            }
        }
    }
}

fn num(s: &str) -> Result<Json, Error> {
    let t = s.strip_prefix('+').unwrap_or(s);
    t.parse::<i64>()
        .map(Json::Int)
        .map_err(|_| Error::value(format!("'{s}' is not an integer")))
}

fn one_or_many(v: Vec<Json>) -> Json {
    if v.len() == 1 {
        // INVARIANT: guarded by `v.len() == 1`.
        v.into_iter().next().expect("one")
    } else {
        Json::Arr(v)
    }
}

/// iCalendar RECUR value -> jCal recur object.
pub fn to_json(parts: &RecurParts) -> Result<Json, Error> {
    let mut m = Vec::new();
    for (k, v) in &parts.0 {
        let key = k.to_ascii_lowercase();
        let kind =
            part_kind(&key).ok_or_else(|| Error::rule(format!("unknown rule part '{k}'")))?;
        let j = match kind {
            PartKind::Text => Json::Str(v.clone()),
            PartKind::Until => Json::Str(until_to_iso(v)?),
            PartKind::Number => num(v)?,
            PartKind::Numbers => one_or_many(v.split(',').map(num).collect::<Result<_, _>>()?),
            PartKind::Strings => {
                one_or_many(v.split(',').map(|s| Json::Str(s.to_string())).collect())
            }
            PartKind::Months => one_or_many(
                v.split(',')
                    .map(|s| {
                        if s.ends_with(['L', 'l']) {
                            Ok(Json::Str(s.to_string()))
                        } else {
                            num(s)
                        }
                    })
                    .collect::<Result<_, _>>()?,
            ),
        };
        m.push((key, j));
    }
    Ok(Json::Obj(m))
}

/// iCalendar RECUR value -> jCal recur object text.
pub fn to_jcal(rrule: &str) -> Result<String, Error> {
    let parts = RecurParts::from_ical(rrule)?;
    parts.to_rule()?;
    let mut out = String::new();
    to_json(&parts)?.write(&mut out);
    Ok(out)
}

/// iCalendar RRULE property -> the jCal property array
/// `["rrule", {}, "recur", {...}]`.
pub fn to_jcal_property(rrule: &str) -> Result<String, Error> {
    Ok(format!("[\"rrule\",{{}},\"recur\",{}]", to_jcal(rrule)?))
}

fn json_scalar(j: &Json, key: &str) -> Result<String, Error> {
    match j {
        Json::Int(n) => Ok(n.to_string()),
        Json::Str(s) => Ok(s.clone()),
        _ => Err(Error::value(format!(
            "jCal {key}: expected a number or string"
        ))),
    }
}

/// jCal recur object -> RECUR parts.
pub fn from_json(j: &Json) -> Result<RecurParts, Error> {
    let obj = match j {
        Json::Obj(m) => m,
        // Also accept the whole property array.
        Json::Arr(a) if a.len() == 4 && a[2] == Json::Str("recur".into()) => {
            return from_json(&a[3]);
        }
        _ => return Err(Error::value("jCal recur value must be a JSON object")),
    };
    let mut out = Vec::new();
    for (k, v) in obj {
        let kind = part_kind(k).ok_or_else(|| {
            Error::rule(format!(
                "unknown jCal recur key '{k}' (keys MUST be lowercase)"
            ))
        })?;
        let items: Vec<&Json> = match v {
            Json::Arr(a) => a.iter().collect(),
            x => alloc::vec![x],
        };
        let ok = match kind {
            PartKind::Text | PartKind::Until => matches!(v, Json::Str(_)),
            PartKind::Number => matches!(v, Json::Int(_)),
            PartKind::Numbers => {
                !items.is_empty() && items.iter().all(|x| matches!(x, Json::Int(_)))
            }
            PartKind::Strings => {
                !items.is_empty() && items.iter().all(|x| matches!(x, Json::Str(_)))
            }
            PartKind::Months => {
                !items.is_empty()
                    && items.iter().all(|x| match x {
                        Json::Int(_) => true,
                        // RFC 7529 §9: strings only for "L" values.
                        Json::Str(s) => s.ends_with(['L', 'l']),
                        _ => false,
                    })
            }
        };
        if !ok {
            return Err(Error::value(format!("jCal recur '{k}': wrong JSON type")));
        }
        let val = match kind {
            PartKind::Until => until_from_iso(&json_scalar(v, k)?)?,
            _ => items
                .iter()
                .map(|x| json_scalar(x, k))
                .collect::<Result<Vec<_>, _>>()?
                .join(","),
        };
        out.push((k.to_ascii_uppercase(), val));
    }
    Ok(RecurParts(out))
}

/// jCal recur object (or property array) text -> iCalendar RECUR value.
pub fn from_jcal(json: &str) -> Result<String, Error> {
    let parts = from_json(&Json::parse(json)?)?;
    parts.to_rule()?;
    Ok(parts.to_ical())
}
