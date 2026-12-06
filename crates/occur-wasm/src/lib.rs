// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! WebAssembly bindings for Occur (ADR-0041; end state, build step 7).
//! Experimental and unpublished.
//!
//! This crate is the raw wasm-bindgen layer. Every operation calls
//! `occur-bindings-core`, the shared binding layer the Python package
//! uses too, so options, errors, collection limits and range queries mean
//! the same in both hosts. The JavaScript API (`parse`, `RecurrenceSet`,
//! `RRule`, `RRuleSet`, `rrulestr`, `Occurrence`) is the hand-written
//! facade in `js/occur.mjs`, typed by `js/index.d.ts`; nothing here is
//! meant to be called directly.
//!
//! What crosses the boundary:
//!
//! - Values as one tab-separated string each (see [`encode`]): kind, key,
//!   the RFC 3339 / RFC 9557 text of `occur_bindings_core::Value`, the
//!   UTC offset, the zone name and the six civil fields. The facade turns
//!   them into `Occurrence` objects.
//! - Errors as a thrown [`RawError`]: kind, one plain line, and the
//!   details (A-PD 5). The facade turns it into an `OccurError`.
//! - Keys (Unix seconds for UTC and zoned sets, civil seconds otherwise)
//!   and indexes as JavaScript numbers, checked here: `NaN`, the
//!   infinities, fractions and integers past `2^53 - 1` are refused
//!   instead of being rounded or wrapped (ADR-0060).

use obc::{BindingError, BindingOptions, NthOrEnd, Set, Value};
use occur_bindings_core as obc;
use wasm_bindgen::prelude::*;

/// `Number.MAX_SAFE_INTEGER`: the largest integer a JavaScript number
/// holds exactly.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

// ---- errors -----------------------------------------------------------

/// An error thrown to JavaScript: an `occur_bindings_core::BindingError`.
#[wasm_bindgen]
#[derive(Debug)]
pub struct RawError(BindingError);

#[wasm_bindgen]
impl RawError {
    /// The stable kind name (`rule`, `value`, `unsupported`, `unbounded`,
    /// `out-of-range`, `step-budget-exceeded`, `limit-exceeded`, `usage`).
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        self.0.kind().as_str().to_string()
    }

    /// One plain line.
    #[wasm_bindgen(getter)]
    pub fn message(&self) -> String {
        self.0.message().to_string()
    }

    /// The full technical message (RFC and ADR references included).
    #[wasm_bindgen(getter, js_name = detailMessage)]
    pub fn detail_message(&self) -> String {
        self.0.details().message.clone()
    }

    /// The iCalendar property the error is about, when known.
    #[wasm_bindgen(getter)]
    pub fn property(&self) -> Option<String> {
        self.0.details().property.clone()
    }

    /// The 1-based rule part of an RRULE error, when known.
    #[wasm_bindgen(getter)]
    pub fn position(&self) -> Option<f64> {
        self.0.details().position.map(|p| p as f64)
    }

    /// The RFC section, when known.
    #[wasm_bindgen(getter)]
    pub fn rfc(&self) -> Option<String> {
        self.0.details().rfc.clone()
    }
}

impl From<BindingError> for RawError {
    fn from(e: BindingError) -> RawError {
        RawError(e)
    }
}

type R<T> = Result<T, RawError>;

// ---- numbers from JavaScript ------------------------------------------

/// A key (seconds) from a JavaScript number: a safe integer, nothing else.
pub fn key_arg(what: &str, x: f64) -> std::result::Result<i64, BindingError> {
    if !x.is_finite() || x.fract() != 0.0 || x.abs() > MAX_SAFE_INTEGER {
        return Err(BindingError::usage(format!(
            "{what} must be an integer number of seconds between -(2^53 - 1) and 2^53 - 1, not {x}"
        )));
    }
    Ok(x as i64)
}

/// A non-negative count or index from a JavaScript number, at most
/// `2^53 - 1`.
pub fn count_arg(what: &str, x: f64) -> std::result::Result<u64, BindingError> {
    if !x.is_finite() || x.fract() != 0.0 || !(0.0..=MAX_SAFE_INTEGER).contains(&x) {
        return Err(BindingError::usage(format!(
            "{what} must be an integer from 0 to 2^53 - 1, not {x}"
        )));
    }
    Ok(x as u64)
}

/// [`count_arg`] as a `usize` (32 bits on wasm32).
pub fn size_arg(what: &str, x: f64) -> std::result::Result<usize, BindingError> {
    let n = count_arg(what, x)?;
    usize::try_from(n).map_err(|_| {
        BindingError::usage(format!(
            "{what} {n} is above {}, the largest this build supports",
            usize::MAX
        ))
    })
}

fn options(
    compat: Option<String>,
    gap: Option<String>,
    step_budget: Option<f64>,
    limit: Option<f64>,
    ignore_unknown: Option<bool>,
) -> R<BindingOptions> {
    let mut o = BindingOptions::new();
    if let Some(c) = compat {
        o = o.with_compat(&c)?;
    }
    if let Some(g) = gap {
        o = o.with_gap(&g)?;
    }
    if let Some(s) = step_budget {
        o = o.with_step_budget(count_arg("stepBudget", s)?);
    }
    if let Some(l) = limit {
        o = o.with_limit(size_arg("limit", l)?);
    }
    Ok(o.with_ignore_unknown(ignore_unknown.unwrap_or(false)))
}

// ---- values to JavaScript ---------------------------------------------

/// One value as the facade reads it: eleven tab-separated fields, kind,
/// key, RFC 3339 / RFC 9557 text, offset seconds (empty for dates and
/// floating times), zone name (empty when none), year, month, day, hour,
/// minute, second. IANA zone names hold no tab.
pub fn encode(v: &Value) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        v.kind.as_str(),
        v.key,
        v,
        v.offset.map(|o| o.to_string()).unwrap_or_default(),
        v.zone.as_deref().unwrap_or(""),
        v.year,
        v.month,
        v.day,
        v.hour,
        v.minute,
        v.second
    )
}

fn encode_all(v: &[Value]) -> Vec<String> {
    v.iter().map(encode).collect()
}

// ---- the set ----------------------------------------------------------

/// A recurrence set (`occur_bindings_core::Set`).
#[wasm_bindgen]
pub struct RawSet(Set);

#[wasm_bindgen]
impl RawSet {
    /// Content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE).
    pub fn parse(
        text: &str,
        compat: Option<String>,
        gap: Option<String>,
        step_budget: Option<f64>,
        limit: Option<f64>,
        ignore_unknown: Option<bool>,
    ) -> R<RawSet> {
        let o = options(compat, gap, step_budget, limit, ignore_unknown)?;
        Ok(RawSet(Set::parse(text, &o)?))
    }

    /// The Layer 1 call: one RRULE value and its required DTSTART.
    #[wasm_bindgen(js_name = fromRule)]
    pub fn from_rule(
        rule: &str,
        dtstart: &str,
        compat: Option<String>,
        gap: Option<String>,
        step_budget: Option<f64>,
        limit: Option<f64>,
        ignore_unknown: Option<bool>,
    ) -> R<RawSet> {
        let o = options(compat, gap, step_budget, limit, ignore_unknown)?;
        Ok(RawSet(Set::from_rule(rule, dtstart, &o)?))
    }

    /// A copy with an override (`start` undefined cancels the instance).
    #[wasm_bindgen(js_name = withOverride)]
    pub fn with_override(
        &self,
        recurrence_id: &str,
        start: Option<String>,
        this_and_future: bool,
    ) -> R<RawSet> {
        Ok(RawSet(self.0.clone().with_override(
            recurrence_id,
            start.as_deref(),
            this_and_future,
        )?))
    }

    pub fn iter(&self) -> R<RawValues> {
        Ok(RawValues(self.0.iter()?))
    }

    #[wasm_bindgen(js_name = iterRev)]
    pub fn iter_rev(&self) -> R<RawRevValues> {
        Ok(RawRevValues(self.0.iter_rev()?))
    }

    pub fn instances(&self) -> R<RawInstances> {
        Ok(RawInstances(self.0.instances()?))
    }

    pub fn after(&self, key: f64, inclusive: bool) -> R<Option<String>> {
        let k = key_arg("after", key)?;
        Ok(self.0.after(k, inclusive)?.as_ref().map(encode))
    }

    pub fn before(&self, key: f64, inclusive: bool) -> R<Option<String>> {
        let k = key_arg("before", key)?;
        Ok(self.0.before(k, inclusive)?.as_ref().map(encode))
    }

    /// `lo < key < hi` (`lo <= key <= hi` when `inclusive`); throws
    /// `limit-exceeded` past the collection limit.
    pub fn between(&self, lo: f64, hi: f64, inclusive: bool) -> R<Vec<String>> {
        let (lo, hi) = (key_arg("after", lo)?, key_arg("before", hi)?);
        let v = self
            .0
            .between(lo, hi, inclusive)?
            .into_result(self.0.limit())?;
        Ok(encode_all(&v))
    }

    /// `lo <= key < hi`; throws `limit-exceeded` past the collection limit.
    #[wasm_bindgen(js_name = betweenHalfOpen)]
    pub fn between_half_open(&self, lo: f64, hi: f64) -> R<Vec<String>> {
        let (lo, hi) = (key_arg("start", lo)?, key_arg("end", hi)?);
        let v = self
            .0
            .between_half_open(lo, hi)?
            .into_result(self.0.limit())?;
        Ok(encode_all(&v))
    }

    /// The whole set in order, at most the collection limit (else
    /// `limit-exceeded`).
    #[wasm_bindgen(js_name = collect)]
    pub fn collect_all(&self) -> R<Vec<String>> {
        let limit = self.0.limit();
        let mut it = self.0.iter()?;
        let v: Vec<Value> = it.by_ref().take(limit.saturating_add(1)).collect();
        if v.len() > limit {
            return Err(BindingError::limit(limit).into());
        }
        Ok(encode_all(&v))
    }

    /// The whole set in descending order, at most the collection limit.
    #[wasm_bindgen(js_name = collectRev)]
    pub fn collect_rev(&self) -> R<Vec<String>> {
        let v = self.0.collect_rev()?.into_result(self.0.limit())?;
        Ok(encode_all(&v))
    }

    pub fn nth(&self, n: f64) -> R<Option<String>> {
        let n = count_arg("nth index", n)?;
        Ok(self.0.nth(n)?.as_ref().map(encode))
    }

    /// `["instance", value]`, `["end", reason]` or `["beyond-count", bound]`.
    #[wasm_bindgen(js_name = nthOrEnd)]
    pub fn nth_or_end(&self, n: f64) -> R<Vec<String>> {
        let n = count_arg("nth index", n)?;
        Ok(match self.0.nth_or_end(n)? {
            NthOrEnd::Instance(v) => vec!["instance".into(), encode(&v)],
            NthOrEnd::End(why) => vec!["end".into(), why.into()],
            NthOrEnd::Beyond(bound) => vec!["beyond-count".into(), bound.to_string()],
        })
    }

    #[wasm_bindgen(js_name = endReason)]
    pub fn end_reason(&self) -> R<String> {
        Ok(self.0.end_reason()?.to_string())
    }

    pub fn contains(&self, key: f64) -> R<bool> {
        Ok(self.0.contains(key_arg("contains", key)?)?)
    }

    /// Triples: RECURRENCE-ID, new start (empty when cancelled), `"1"`
    /// for RANGE=THISANDFUTURE else `"0"`.
    pub fn overrides(&self) -> R<Vec<String>> {
        let mut out = Vec::new();
        for o in self.0.overrides()? {
            out.push(encode(&o.recurrence_id));
            out.push(o.start.as_ref().map(encode).unwrap_or_default());
            out.push(if o.this_and_future { "1" } else { "0" }.into());
        }
        Ok(out)
    }

    pub fn dtstart(&self) -> R<String> {
        Ok(encode(&self.0.dtstart()?))
    }

    /// One English text per RRULE (English only; the wording may change).
    #[wasm_bindgen(js_name = toText)]
    pub fn to_text(&self) -> Vec<String> {
        self.0.to_text()
    }

    #[wasm_bindgen(js_name = toIcsLines)]
    pub fn to_ics_lines(&self) -> R<Vec<String>> {
        Ok(self.0.to_ics_lines()?)
    }

    /// DTSTART's value type: `date`, `floating`, `utc` or `zoned`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        self.0.kind().as_str().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn compat(&self) -> String {
        self.0.compat().to_string()
    }

    #[wasm_bindgen(getter, js_name = stepBudget)]
    pub fn step_budget(&self) -> f64 {
        self.0.step_budget() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn limit(&self) -> f64 {
        self.0.limit() as f64
    }
}

/// Forward iteration, fetched in batches.
#[wasm_bindgen]
pub struct RawValues(obc::Values);

#[wasm_bindgen]
impl RawValues {
    /// Up to `n` more values; fewer means the set ended.
    #[wasm_bindgen(js_name = nextBatch)]
    pub fn next_batch(&mut self, n: usize) -> Vec<String> {
        encode_all(&self.0.take_batch(n))
    }

    /// Why the set ended, once a batch came back short.
    #[wasm_bindgen(js_name = endReason)]
    pub fn end_reason(&self) -> Option<String> {
        self.0.end_reason().map(String::from)
    }
}

/// Reverse iteration, fetched in batches.
#[wasm_bindgen]
pub struct RawRevValues(obc::RevValues);

#[wasm_bindgen]
impl RawRevValues {
    #[wasm_bindgen(js_name = nextBatch)]
    pub fn next_batch(&mut self, n: usize) -> Vec<String> {
        encode_all(&self.0.take_batch(n))
    }
}

/// Forward iteration with RECURRENCE-IDs, fetched in batches.
#[wasm_bindgen]
pub struct RawInstances(obc::Instances);

#[wasm_bindgen]
impl RawInstances {
    /// Pairs: start, RECURRENCE-ID, start, RECURRENCE-ID, ...
    #[wasm_bindgen(js_name = nextBatch)]
    pub fn next_batch(&mut self, n: usize) -> Vec<String> {
        let mut out = Vec::new();
        for i in self.0.take_batch(n) {
            out.push(encode(&i.start));
            out.push(encode(&i.recurrence_id));
        }
        out
    }
}

// ---- functions --------------------------------------------------------

/// An RRULE value in English (English only; the wording may change).
#[wasm_bindgen(js_name = ruleToText)]
pub fn rule_to_text(rule: &str) -> R<String> {
    Ok(obc::rule_to_text(rule)?)
}

#[wasm_bindgen(js_name = toJcal)]
pub fn to_jcal(rule: &str) -> R<String> {
    Ok(obc::to_jcal(rule)?)
}

#[wasm_bindgen(js_name = fromJcal)]
pub fn from_jcal(json: &str) -> R<String> {
    Ok(obc::from_jcal(json)?)
}

#[wasm_bindgen(js_name = toXcal)]
pub fn to_xcal(rule: &str) -> R<String> {
    Ok(obc::to_xcal(rule)?)
}

#[wasm_bindgen(js_name = fromXcal)]
pub fn from_xcal(xml: &str) -> R<String> {
    Ok(obc::from_xcal(xml)?)
}

/// The IANA tzdb version bundled into this build (ADR-0053).
#[wasm_bindgen(js_name = tzdbVersion)]
pub fn tzdb_version() -> String {
    obc::tzdb_version().to_string()
}

/// The compatibility preset names.
#[wasm_bindgen(js_name = compatNames)]
pub fn compat_names() -> Vec<String> {
    obc::compat_names().iter().map(|s| s.to_string()).collect()
}

/// `DEFAULT_COLLECTION_LIMIT`.
#[wasm_bindgen(js_name = defaultCollectionLimit)]
pub fn default_collection_limit() -> f64 {
    obc::DEFAULT_COLLECTION_LIMIT as f64
}

/// `DEFAULT_STEP_BUDGET`.
#[wasm_bindgen(js_name = defaultStepBudget)]
pub fn default_step_budget() -> f64 {
    obc::DEFAULT_STEP_BUDGET as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_refuse_non_integers_and_unsafe_integers() {
        assert_eq!(key_arg("k", 1_741_332_600.0).unwrap(), 1_741_332_600);
        assert_eq!(key_arg("k", -5.0).unwrap(), -5);
        assert_eq!(
            key_arg("k", MAX_SAFE_INTEGER).unwrap(),
            9_007_199_254_740_991
        );
        for bad in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            0.5,
            MAX_SAFE_INTEGER + 2.0,
        ] {
            let e = key_arg("contains", bad).unwrap_err();
            assert_eq!(e.kind(), obc::ErrorKind::Usage, "{bad}");
            assert!(e.message().starts_with("contains must be an integer"));
        }
    }

    #[test]
    fn counts_are_non_negative_safe_integers() {
        assert_eq!(count_arg("n", 0.0).unwrap(), 0);
        assert_eq!(count_arg("n", MAX_SAFE_INTEGER).unwrap(), (1u64 << 53) - 1);
        for bad in [-1.0, 1.5, f64::NAN, f64::INFINITY, MAX_SAFE_INTEGER + 2.0] {
            assert!(count_arg("n", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn options_by_name_and_bad_names() {
        let o = options(
            Some("rrule-js".into()),
            Some("skip".into()),
            None,
            Some(5.0),
            None,
        )
        .unwrap();
        assert_eq!(o.compat(), "rrule-js");
        assert_eq!(o.limit(), 5);
        assert_eq!(
            options(Some("nope".into()), None, None, None, None)
                .unwrap_err()
                .0
                .kind(),
            obc::ErrorKind::Usage
        );
        assert!(options(None, Some("fold".into()), None, None, None).is_err());
        assert!(options(None, None, Some(-1.0), None, None).is_err());
    }

    #[test]
    fn encoding_carries_the_shared_text() {
        let o = BindingOptions::new();
        let s = Set::from_rule(
            "FREQ=DAILY;COUNT=5",
            "TZID=America/New_York:20250307T023000",
            &o,
        )
        .unwrap();
        let v: Vec<String> = s.iter().unwrap().map(|v| encode(&v)).collect();
        assert_eq!(v.len(), 5);
        assert_eq!(
            v[0],
            "zoned\t1741332600\t2025-03-07T02:30:00-05:00[America/New_York]\t-18000\tAmerica/New_York\t2025\t3\t7\t2\t30\t0"
        );
        // The DST gap instance is shifted (ADR-0005).
        assert!(v[2].contains("2025-03-09T03:30:00-04:00[America/New_York]"));
        let d = Set::from_rule("FREQ=DAILY;COUNT=1", "VALUE=DATE:20260105", &o).unwrap();
        assert_eq!(
            encode(&d.dtstart().unwrap()),
            "date\t1767571200\t2026-01-05\t\t\t2026\t1\t5\t0\t0\t0"
        );
    }

    #[test]
    fn collection_limit_is_enforced() {
        let o = BindingOptions::new().with_limit(3);
        let s = Set::from_rule("FREQ=DAILY", "20260101T000000Z", &o).unwrap();
        let raw = RawSet(s);
        let e = raw.collect_all().unwrap_err();
        assert_eq!(e.kind(), "limit-exceeded");
        let e = raw
            .between(1_767_225_600.0, 1_767_225_600.0 + 10.0 * 86_400.0, true)
            .unwrap_err();
        assert_eq!(e.kind(), "limit-exceeded");
        assert_eq!(
            raw.between(1_767_225_600.0, 1_767_225_600.0 + 86_400.0, true)
                .unwrap()
                .len(),
            2
        );
    }
}
