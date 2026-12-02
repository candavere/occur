// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! xCal RECUR codec (RFC 6321 §3.6.10 and Appendix A, RFC 7529 §8 and
//! Appendix A). ADR-0039.
//!
//! Output follows the element order of the RELAX NG `value-recur` pattern
//! as extended by RFC 7529 Appendix A: rscale, freq, until|count,
//! interval, bysecond, byminute, byhour, byday, bymonthday, byyearday,
//! byweekno, bymonth, bysetpos, wkst, skip. Multi-valued parts repeat the
//! element. The parser accepts the children in any order but keeps their
//! document order.

use super::{RecurParts, part_kind, until_from_iso, until_to_iso};
use crate::error::Error;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The xCal namespace (RFC 6321 §3).
pub const NS: &str = "urn:ietf:params:xml:ns:icalendar-2.0";

const ORDER: &[&str] = &[
    "rscale",
    "freq",
    "until",
    "count",
    "interval",
    "bysecond",
    "byminute",
    "byhour",
    "byday",
    "bymonthday",
    "byyearday",
    "byweekno",
    "bymonth",
    "bysetpos",
    "wkst",
    "skip",
];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape(s: &str) -> Result<String, Error> {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let end = rest[i..]
            .find(';')
            .ok_or_else(|| Error::value("xCal: bad entity"))?
            + i;
        out.push(match &rest[i + 1..end] {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            e => return Err(Error::value(format!("xCal: unsupported entity '&{e};'"))),
        });
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// iCalendar RECUR value -> `<recur>` element.
pub fn to_xcal(rrule: &str) -> Result<String, Error> {
    let parts = RecurParts::from_ical(rrule)?;
    parts.to_rule()?;
    let mut out = String::from("<recur>");
    for name in ORDER {
        for (k, v) in parts.0.iter().filter(|(k, _)| k.eq_ignore_ascii_case(name)) {
            let _ = k;
            let vals: Vec<String> = if *name == "until" {
                alloc::vec![until_to_iso(v)?]
            } else if matches!(
                *name,
                "rscale" | "freq" | "count" | "interval" | "wkst" | "skip"
            ) {
                alloc::vec![v.clone()]
            } else {
                v.split(',')
                    .map(|x| String::from(x.strip_prefix('+').unwrap_or(x)))
                    .collect()
            };
            for x in vals {
                out.push_str(&format!("<{name}>{}</{name}>", escape(&x)));
            }
        }
    }
    out.push_str("</recur>");
    Ok(out)
}

/// `<recur>` element -> iCalendar RECUR value.
pub fn from_xcal(xml: &str) -> Result<String, Error> {
    let parts = parse(xml)?;
    parts.to_rule()?;
    Ok(parts.to_ical())
}

fn skip_misc(s: &str) -> &str {
    let mut s = s.trim_start();
    loop {
        if let Some(r) = s.strip_prefix("<!--") {
            match r.find("-->") {
                Some(i) => s = r[i + 3..].trim_start(),
                None => return s,
            }
        } else if s.starts_with("<?") {
            match s.find("?>") {
                Some(i) => s = s[i + 2..].trim_start(),
                None => return s,
            }
        } else {
            return s;
        }
    }
}

fn parse(xml: &str) -> Result<RecurParts, Error> {
    let bad = |m: &str| Error::value(format!("xCal: {m}"));
    let s = skip_misc(xml);
    let open_end = s.find('>').ok_or_else(|| bad("no <recur>"))?;
    let open = &s[..open_end + 1];
    let tag = open.trim_start_matches('<').trim_end_matches('>').trim();
    let (name, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
    let local = name.rsplit(':').next().unwrap_or(name);
    if local != "recur" {
        return Err(bad("root element must be <recur>"));
    }
    let attrs = attrs.trim();
    if !attrs.is_empty() {
        // Only a namespace declaration for the xCal namespace is accepted.
        let ok = attrs
            .split_whitespace()
            .all(|a| a.starts_with("xmlns") && a.contains(NS));
        if !ok {
            return Err(bad("unexpected attributes on <recur>"));
        }
    }
    let prefix = name.strip_suffix("recur").unwrap_or("");
    let close = format!("</{name}>");
    let mut body = &s[open_end + 1..];
    let end = body.rfind(&close).ok_or_else(|| bad("no </recur>"))?;
    if !skip_misc(&body[end + close.len()..]).is_empty() {
        return Err(bad("content after </recur>"));
    }
    body = &body[..end];
    let mut out: Vec<(String, String)> = Vec::new();
    loop {
        body = skip_misc(body);
        if body.is_empty() {
            break;
        }
        let r = body
            .strip_prefix('<')
            .ok_or_else(|| bad("text outside elements"))?;
        let gt = r.find('>').ok_or_else(|| bad("unterminated tag"))?;
        let el = r[..gt].trim();
        let el_local = el
            .strip_prefix(prefix)
            .ok_or_else(|| bad("element in another namespace prefix"))?;
        if part_kind(el_local).is_none() {
            return Err(bad(&format!("unknown element <{el}>")));
        }
        let rest = &r[gt + 1..];
        let close = format!("</{el}>");
        let ci = rest
            .find(&close)
            .ok_or_else(|| bad(&format!("no </{el}>")))?;
        let text = unescape(rest[..ci].trim())?;
        if text.contains('<') {
            return Err(bad("nested elements are not allowed in recur parts"));
        }
        let key = el_local.to_ascii_uppercase();
        let val = if el_local == "until" {
            until_from_iso(&text)?
        } else {
            text
        };
        match out.iter_mut().find(|(k, _)| *k == key) {
            // Repeated list elements become one comma-separated part.
            Some((_, v))
                if !matches!(
                    el_local,
                    "freq" | "until" | "count" | "interval" | "wkst" | "rscale" | "skip"
                ) =>
            {
                v.push(',');
                v.push_str(&val);
            }
            Some(_) => return Err(bad(&format!("<{el}> repeated"))),
            None => out.push((key, val)),
        }
        body = &rest[ci + close.len()..];
    }
    Ok(RecurParts(out))
}
