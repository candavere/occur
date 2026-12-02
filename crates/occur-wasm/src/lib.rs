// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! WebAssembly bindings for Occur (ADR-0041), Apache-2.0 (ADR-0022).
//!
//! Exposes a `RecurrenceSet` class to JavaScript. Instances are returned
//! as RFC 3339 strings (zoned values carry `[zone]`) and keys as numbers
//! (Unix seconds for UTC / zoned sets, civil seconds otherwise).

use occur::codec::{jcal, xcal};
use occur::{GapPolicy, Options};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

fn js(e: occur::Error) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
pub struct RecurrenceSet(occur::RecurrenceSet);

#[wasm_bindgen]
impl RecurrenceSet {
    /// Parse content lines. `gap` is "shift" (default) or "skip".
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, gap: Option<String>) -> Result<RecurrenceSet, JsError> {
        let gap = match gap.as_deref() {
            None | Some("shift") => GapPolicy::Shift,
            Some("skip") => GapPolicy::Skip,
            Some(g) => return Err(JsError::new(&format!("unknown gap policy '{g}'"))),
        };
        let opts = Options::default()
            .with_calendars(Arc::new(occur_icu::IcuCalendars))
            .with_gap(gap);
        occur::RecurrenceSet::parse_with(text, &opts)
            .map(RecurrenceSet)
            .map_err(js)
    }

    /// The first `limit` instances.
    pub fn list(&self, limit: usize) -> Result<Vec<String>, JsError> {
        Ok(self
            .0
            .iter()
            .map_err(js)?
            .take(limit)
            .map(|o| o.to_string())
            .collect())
    }

    /// Keys of the first `limit` instances.
    pub fn keys(&self, limit: usize) -> Result<Vec<f64>, JsError> {
        Ok(self
            .0
            .iter()
            .map_err(js)?
            .take(limit)
            .map(|o| o.key() as f64)
            .collect())
    }

    /// Instances with key in `[lo, hi)`.
    pub fn between(&self, lo: f64, hi: f64) -> Result<Vec<String>, JsError> {
        Ok(self
            .0
            .between_keys(lo as i64, hi as i64)
            .map_err(js)?
            .iter()
            .map(|o| o.to_string())
            .collect())
    }

    pub fn contains(&self, key: f64) -> Result<bool, JsError> {
        let k = key as i64;
        Ok(self
            .0
            .between_keys(k, k + 1)
            .map_err(js)?
            .iter()
            .any(|o| o.key() == k))
    }

    /// The `n`th instance (from 0), or `undefined` past the end. `n` is a
    /// JavaScript number: a non-integer, a negative number or one above
    /// the largest index this build can address (`usize::MAX`, 4294967295
    /// on wasm32) throws instead of wrapping (F2).
    pub fn nth(&self, n: f64) -> Result<Option<String>, JsError> {
        Ok(self.0.nth(index64(n)?).map_err(js)?.map(|o| o.to_string()))
    }

    /// Why the set ends before its `n`th instance ("count", "until",
    /// "range-end", "empty-span", "exhausted"), or `undefined` when that
    /// instance exists (ADR-0052).
    #[wasm_bindgen(js_name = nthEndReason)]
    pub fn nth_end_reason(&self, n: f64) -> Result<Option<String>, JsError> {
        Ok(match self.0.nth_or_end(index64(n)?).map_err(js)? {
            occur::Nth::Instance(_) => None,
            occur::Nth::End(why) => Some(why.as_str().to_string()),
            // Nth::Beyond (round 7): every RRULE has COUNT and `n` is past it.
            _ => Some("beyond-count".to_string()),
        })
    }

    /// Why the set ends, when it has at most `limit` instances; otherwise
    /// `undefined` (ADR-0052).
    #[wasm_bindgen(js_name = endReason)]
    pub fn end_reason(&self, limit: usize) -> Result<Option<String>, JsError> {
        let mut it = self.0.iter().map_err(js)?;
        if it.by_ref().take(limit).count() == limit && it.next().is_some() {
            return Ok(None);
        }
        Ok(it.end_reason().map(|w| w.as_str().to_string()))
    }
}

/// The IANA tzdb version bundled into this build (ADR-0053).
#[wasm_bindgen(js_name = tzdbVersion)]
pub fn tzdb_version() -> String {
    occur::tzdb_version().to_string()
}

#[wasm_bindgen(js_name = toJcal)]
pub fn to_jcal(rrule: &str) -> Result<String, JsError> {
    jcal::to_jcal(rrule).map_err(js)
}
#[wasm_bindgen(js_name = fromJcal)]
pub fn from_jcal(json: &str) -> Result<String, JsError> {
    jcal::from_jcal(json).map_err(js)
}
#[wasm_bindgen(js_name = toXcal)]
pub fn to_xcal(rrule: &str) -> Result<String, JsError> {
    xcal::to_xcal(rrule).map_err(js)
}
#[wasm_bindgen(js_name = fromXcal)]
pub fn from_xcal(xml: &str) -> Result<String, JsError> {
    xcal::from_xcal(xml).map_err(js)
}

/// A JavaScript number as an index (ADR-0060): wasm-bindgen would otherwise wrap
/// it modulo 2^32 into a `usize`.
fn index64(n: f64) -> Result<u64, JsError> {
    // usize is at most 64 bits on every target this crate builds for.
    index(n).map(|i| u64::try_from(i).unwrap_or(u64::MAX))
}

fn index(n: f64) -> Result<usize, JsError> {
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return Err(JsError::new("nth needs a non-negative integer"));
    }
    if n > usize::MAX as f64 {
        return Err(JsError::new(&format!(
            "nth index {n} is above {}, the largest index this build supports",
            usize::MAX
        )));
    }
    Ok(n as usize)
}
