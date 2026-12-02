// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Python bindings for Occur (ADR-0041). The extension module `occur` is
//! Apache-2.0 like the rest of the project (ADR-0022).
//!
//! ```python
//! import occur
//! s = occur.RecurrenceSet("DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5")
//! s.list()        # ['2025-03-07T02:30:00-05:00[America/New_York]', ...]
//! ```

use occur_core::codec::{jcal, xcal};
use occur_core::{GapPolicy, Nth, Occurrence, Options, RecurrenceSet as Core};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use std::sync::Arc;

fn err(e: occur_core::Error) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn pair(o: &Occurrence) -> (i64, String) {
    (o.key(), o.to_string())
}

/// A parsed recurrence set (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE).
#[pyclass(name = "RecurrenceSet", module = "occur", frozen)]
struct PySet(Core);

#[pymethods]
impl PySet {
    #[new]
    #[pyo3(signature = (text, gap = "shift"))]
    fn new(text: &str, gap: &str) -> PyResult<PySet> {
        let gap = match gap {
            "shift" => GapPolicy::Shift,
            "skip" => GapPolicy::Skip,
            g => return Err(PyValueError::new_err(format!("unknown gap policy '{g}'"))),
        };
        let opts = Options::default()
            .with_calendars(Arc::new(occur_icu::IcuCalendars))
            .with_gap(gap);
        Core::parse_with(text, &opts).map(PySet).map_err(err)
    }

    /// The first `limit` instances as RFC 3339 strings (zoned values carry
    /// `[zone]`).
    #[pyo3(signature = (limit = 100))]
    fn list(&self, limit: usize) -> PyResult<Vec<String>> {
        Ok(self
            .0
            .iter()
            .map_err(err)?
            .take(limit)
            .map(|o| o.to_string())
            .collect())
    }

    /// The first `limit` instances as `(key, text)`; `key` is Unix seconds
    /// for UTC / zoned sets and civil seconds since 1970 otherwise.
    #[pyo3(signature = (limit = 100))]
    fn instances(&self, limit: usize) -> PyResult<Vec<(i64, String)>> {
        Ok(self
            .0
            .iter()
            .map_err(err)?
            .take(limit)
            .map(|o| pair(&o))
            .collect())
    }

    /// Instances with key in `[lo, hi)`.
    fn between(&self, lo: i64, hi: i64) -> PyResult<Vec<(i64, String)>> {
        Ok(self
            .0
            .between_keys(lo, hi)
            .map_err(err)?
            .iter()
            .map(pair)
            .collect())
    }

    fn contains(&self, key: i64) -> PyResult<bool> {
        Ok(self
            .0
            .between_keys(key, key.saturating_add(1))
            .map_err(err)?
            .iter()
            .any(|o| o.key() == key))
    }

    fn nth(&self, n: u64) -> PyResult<Option<(i64, String)>> {
        Ok(self.0.nth(n).map_err(err)?.as_ref().map(pair))
    }

    /// `(instance, None)` for the n-th instance, or `(None, reason)` when
    /// the set ends before it: "count", "until", "range-end",
    /// "empty-span" or "exhausted" (ADR-0052).
    #[allow(clippy::type_complexity)]
    fn nth_or_end(&self, n: u64) -> PyResult<(Option<(i64, String)>, Option<&'static str>)> {
        Ok(match self.0.nth_or_end(n).map_err(err)? {
            Nth::Instance(o) => (Some(pair(&o)), None),
            Nth::End(why) => (None, Some(why.as_str())),
            // Nth::Beyond (round 7): every RRULE has COUNT and `n` is past it.
            _ => (None, Some("beyond-count")),
        })
    }

    /// The first `limit` instances and why the set ended, or `None` for
    /// the reason when `limit` cut the list first (ADR-0052).
    #[pyo3(signature = (limit = 100))]
    fn expand(&self, limit: usize) -> PyResult<(Vec<String>, Option<&'static str>)> {
        let mut it = self.0.iter().map_err(err)?;
        let v: Vec<String> = it.by_ref().take(limit).map(|o| o.to_string()).collect();
        let why = if v.len() < limit {
            it.end_reason()
        } else {
            // The list is full; the set ended only if nothing follows.
            match it.next() {
                None => it.end_reason(),
                Some(_) => None,
            }
        };
        Ok((v, why.map(|w| w.as_str())))
    }
}

/// The IANA tzdb version bundled into this build (ADR-0053).
#[pyfunction]
fn tzdb_version() -> &'static str {
    occur_core::tzdb_version()
}

#[pyfunction]
fn to_jcal(rrule: &str) -> PyResult<String> {
    jcal::to_jcal(rrule).map_err(err)
}
#[pyfunction]
fn from_jcal(json: &str) -> PyResult<String> {
    jcal::from_jcal(json).map_err(err)
}
#[pyfunction]
fn to_xcal(rrule: &str) -> PyResult<String> {
    xcal::to_xcal(rrule).map_err(err)
}
#[pyfunction]
fn from_xcal(xml: &str) -> PyResult<String> {
    xcal::from_xcal(xml).map_err(err)
}

#[pymodule]
fn occur(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySet>()?;
    m.add_function(wrap_pyfunction!(to_jcal, m)?)?;
    m.add_function(wrap_pyfunction!(from_jcal, m)?)?;
    m.add_function(wrap_pyfunction!(to_xcal, m)?)?;
    m.add_function(wrap_pyfunction!(from_xcal, m)?)?;
    m.add_function(wrap_pyfunction!(tzdb_version, m)?)?;
    m.add("__license__", "Apache-2.0")?;
    Ok(())
}
