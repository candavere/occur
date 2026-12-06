// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The compiled half of the Python package `occur` (ADR-0041; end state,
//! build step 6): the extension module `occur._occur`. Experimental and
//! unpublished. The Python API is `python/occur/__init__.py`, which turns
//! the plain tuples returned here into `datetime` values; this module is
//! private to it.
//!
//! Everything goes through `occur-bindings-core`, the binding layer shared
//! with the other host languages (never through `occur-ffi`). Every call
//! that expands releases the GIL (`Python::detach`), and the module
//! declares itself safe without the GIL for free-threaded Python 3.13t.

use occur_bindings_core::{
    self as core, BindingError, BindingOptions, Instance, Instances, NthOrEnd, RevValues, Set,
    Value, Values,
};
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use std::sync::Mutex;

/// One instance for Python: key, kind, year, month, day, hour, minute,
/// second, UTC offset in seconds, zone name.
type Tup = (
    i64,
    &'static str,
    i32,
    u8,
    u8,
    u8,
    u8,
    u8,
    Option<i32>,
    Option<String>,
);

fn tup(v: Value) -> Tup {
    (
        v.key,
        v.kind.as_str(),
        v.year,
        v.month,
        v.day,
        v.hour,
        v.minute,
        v.second,
        v.offset,
        v.zone,
    )
}

fn class_name(kind: core::ErrorKind) -> &'static str {
    match kind {
        core::ErrorKind::Rule => "RuleError",
        core::ErrorKind::Unsupported => "UnsupportedError",
        core::ErrorKind::Unbounded => "UnboundedError",
        core::ErrorKind::OutOfRange => "OutOfRangeError",
        core::ErrorKind::StepBudgetExceeded => "StepBudgetExceeded",
        core::ErrorKind::LimitExceeded => "LimitExceeded",
        core::ErrorKind::Usage => "UsageError",
        _ => "InvalidValueError",
    }
}

/// The Python exception for a binding error: the class of its kind from
/// `occur._errors`, built with the one-line message, the kind name and a
/// dict of details (A-PD 5).
fn pyerr(py: Python<'_>, e: BindingError) -> PyErr {
    let made = (|| -> PyResult<PyErr> {
        let cls = py.import("occur._errors")?.getattr(class_name(e.kind()))?;
        let d = PyDict::new(py);
        let det = e.details();
        d.set_item("message", &det.message)?;
        d.set_item("property", det.property.as_deref())?;
        d.set_item("position", det.position)?;
        d.set_item("rfc", det.rfc.as_deref())?;
        let value = cls.call1((e.message(), e.kind().as_str(), d))?;
        Ok(PyErr::from_value(value))
    })();
    made.unwrap_or_else(|err| err)
}

fn poisoned() -> PyErr {
    PyRuntimeError::new_err("an earlier call panicked while iterating")
}

fn options(
    compat: Option<&str>,
    gap: Option<&str>,
    step_budget: Option<u64>,
    limit: Option<usize>,
    ignore_unknown: bool,
) -> Result<BindingOptions, BindingError> {
    let mut o = BindingOptions::new().with_ignore_unknown(ignore_unknown);
    if let Some(c) = compat {
        o = o.with_compat(c)?;
    }
    if let Some(g) = gap {
        o = o.with_gap(g)?;
    }
    if let Some(s) = step_budget {
        o = o.with_step_budget(s);
    }
    if let Some(l) = limit {
        o = o.with_limit(l);
    }
    Ok(o)
}

/// A parsed recurrence set (private; wrapped by `occur.RecurrenceSet`).
#[pyclass(name = "_Set", module = "occur._occur", frozen)]
struct PySet(Set);

#[pymethods]
impl PySet {
    #[staticmethod]
    #[pyo3(signature = (text, compat = None, gap = None, step_budget = None, limit = None, ignore_unknown = false))]
    fn parse(
        py: Python<'_>,
        text: &str,
        compat: Option<&str>,
        gap: Option<&str>,
        step_budget: Option<u64>,
        limit: Option<usize>,
        ignore_unknown: bool,
    ) -> PyResult<PySet> {
        py.detach(|| {
            let o = options(compat, gap, step_budget, limit, ignore_unknown)?;
            Set::parse(text, &o)
        })
        .map(PySet)
        .map_err(|e| pyerr(py, e))
    }

    #[staticmethod]
    #[pyo3(signature = (rule, dtstart, compat = None, gap = None, step_budget = None, limit = None, ignore_unknown = false))]
    #[allow(clippy::too_many_arguments)]
    fn from_rule(
        py: Python<'_>,
        rule: &str,
        dtstart: &str,
        compat: Option<&str>,
        gap: Option<&str>,
        step_budget: Option<u64>,
        limit: Option<usize>,
        ignore_unknown: bool,
    ) -> PyResult<PySet> {
        py.detach(|| {
            let o = options(compat, gap, step_budget, limit, ignore_unknown)?;
            Set::from_rule(rule, dtstart, &o)
        })
        .map(PySet)
        .map_err(|e| pyerr(py, e))
    }

    #[pyo3(signature = (recurrence_id, start = None, this_and_future = false))]
    fn with_override(
        &self,
        py: Python<'_>,
        recurrence_id: &str,
        start: Option<&str>,
        this_and_future: bool,
    ) -> PyResult<PySet> {
        py.detach(|| {
            self.0
                .clone()
                .with_override(recurrence_id, start, this_and_future)
        })
        .map(PySet)
        .map_err(|e| pyerr(py, e))
    }

    fn iter(&self, py: Python<'_>) -> PyResult<PyValues> {
        py.detach(|| self.0.iter())
            .map(|it| PyValues(Mutex::new(it)))
            .map_err(|e| pyerr(py, e))
    }

    fn iter_rev(&self, py: Python<'_>) -> PyResult<PyRevValues> {
        py.detach(|| self.0.iter_rev())
            .map(|it| PyRevValues(Mutex::new(it)))
            .map_err(|e| pyerr(py, e))
    }

    fn instances(&self, py: Python<'_>) -> PyResult<PyInstances> {
        py.detach(|| self.0.instances())
            .map(|it| PyInstances(Mutex::new(it)))
            .map_err(|e| pyerr(py, e))
    }

    fn after(&self, py: Python<'_>, key: i64, inclusive: bool) -> PyResult<Option<Tup>> {
        py.detach(|| self.0.after(key, inclusive))
            .map(|v| v.map(tup))
            .map_err(|e| pyerr(py, e))
    }

    fn before(&self, py: Python<'_>, key: i64, inclusive: bool) -> PyResult<Option<Tup>> {
        py.detach(|| self.0.before(key, inclusive))
            .map(|v| v.map(tup))
            .map_err(|e| pyerr(py, e))
    }

    /// Instances with `lo <= key < hi`; raises `LimitExceeded` past the
    /// collection limit.
    fn between_half_open(&self, py: Python<'_>, lo: i64, hi: i64) -> PyResult<Vec<Tup>> {
        let limit = self.0.limit();
        py.detach(|| self.0.between_half_open(lo, hi)?.into_result(limit))
            .map(|v| v.into_iter().map(tup).collect())
            .map_err(|e| pyerr(py, e))
    }

    fn nth(&self, py: Python<'_>, n: u64) -> PyResult<Option<Tup>> {
        py.detach(|| self.0.nth(n))
            .map(|v| v.map(tup))
            .map_err(|e| pyerr(py, e))
    }

    /// `(instance, None)`, or `(None, reason)` when the set ends first.
    fn nth_or_end(&self, py: Python<'_>, n: u64) -> PyResult<(Option<Tup>, Option<String>)> {
        py.detach(|| self.0.nth_or_end(n))
            .map(|r| match r {
                NthOrEnd::Instance(v) => (Some(tup(v)), None),
                NthOrEnd::End(why) => (None, Some(why.to_string())),
                NthOrEnd::Beyond(_) => (None, Some("beyond-count".to_string())),
            })
            .map_err(|e| pyerr(py, e))
    }

    fn end_reason(&self, py: Python<'_>) -> PyResult<&'static str> {
        py.detach(|| self.0.end_reason()).map_err(|e| pyerr(py, e))
    }

    fn contains(&self, py: Python<'_>, key: i64) -> PyResult<bool> {
        py.detach(|| self.0.contains(key)).map_err(|e| pyerr(py, e))
    }

    #[allow(clippy::type_complexity)]
    fn overrides(&self, py: Python<'_>) -> PyResult<Vec<(Tup, Option<Tup>, bool)>> {
        self.0
            .overrides()
            .map(|v| {
                v.into_iter()
                    .map(|o| (tup(o.recurrence_id), o.start.map(tup), o.this_and_future))
                    .collect()
            })
            .map_err(|e| pyerr(py, e))
    }

    fn dtstart(&self, py: Python<'_>) -> PyResult<Tup> {
        self.0.dtstart().map(tup).map_err(|e| pyerr(py, e))
    }

    fn to_text(&self) -> Vec<String> {
        self.0.to_text()
    }

    fn to_ics_lines(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        self.0.to_ics_lines().map_err(|e| pyerr(py, e))
    }

    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind().as_str()
    }

    #[getter]
    fn compat(&self) -> String {
        self.0.compat().to_string()
    }

    #[getter]
    fn step_budget(&self) -> u64 {
        self.0.step_budget()
    }

    #[getter]
    fn limit(&self) -> usize {
        self.0.limit()
    }
}

/// Forward iteration in batches (private).
#[pyclass(name = "_Values", module = "occur._occur", frozen)]
struct PyValues(Mutex<Values>);

#[pymethods]
impl PyValues {
    fn next_batch(&self, py: Python<'_>, n: usize) -> PyResult<Vec<Tup>> {
        py.detach(|| {
            self.0
                .lock()
                .map(|mut it| it.take_batch(n).into_iter().map(tup).collect())
                .map_err(|_| ())
        })
        .map_err(|_| poisoned())
    }

    fn end_reason(&self) -> PyResult<Option<&'static str>> {
        self.0
            .lock()
            .map(|it| it.end_reason())
            .map_err(|_| poisoned())
    }
}

/// Reverse iteration in batches (private).
#[pyclass(name = "_RevValues", module = "occur._occur", frozen)]
struct PyRevValues(Mutex<RevValues>);

#[pymethods]
impl PyRevValues {
    fn next_batch(&self, py: Python<'_>, n: usize) -> PyResult<Vec<Tup>> {
        py.detach(|| {
            self.0
                .lock()
                .map(|mut it| it.take_batch(n).into_iter().map(tup).collect())
                .map_err(|_| ())
        })
        .map_err(|_| poisoned())
    }
}

/// Iteration with RECURRENCE-IDs in batches (private).
#[pyclass(name = "_Instances", module = "occur._occur", frozen)]
struct PyInstances(Mutex<Instances>);

#[pymethods]
impl PyInstances {
    fn next_batch(&self, py: Python<'_>, n: usize) -> PyResult<Vec<(Tup, Tup)>> {
        py.detach(|| {
            self.0
                .lock()
                .map(|mut it| {
                    it.take_batch(n)
                        .into_iter()
                        .map(|i: Instance| (tup(i.start), tup(i.recurrence_id)))
                        .collect()
                })
                .map_err(|_| ())
        })
        .map_err(|_| poisoned())
    }
}

#[pyfunction]
fn rule_to_text(py: Python<'_>, rule: &str) -> PyResult<String> {
    core::rule_to_text(rule).map_err(|e| pyerr(py, e))
}

#[pyfunction]
fn to_jcal(py: Python<'_>, rule: &str) -> PyResult<String> {
    core::to_jcal(rule).map_err(|e| pyerr(py, e))
}

#[pyfunction]
fn from_jcal(py: Python<'_>, json: &str) -> PyResult<String> {
    core::from_jcal(json).map_err(|e| pyerr(py, e))
}

#[pyfunction]
fn to_xcal(py: Python<'_>, rule: &str) -> PyResult<String> {
    core::to_xcal(rule).map_err(|e| pyerr(py, e))
}

#[pyfunction]
fn from_xcal(py: Python<'_>, xml: &str) -> PyResult<String> {
    core::from_xcal(xml).map_err(|e| pyerr(py, e))
}

/// The IANA tzdb version bundled into this build (ADR-0053).
#[pyfunction]
fn tzdb_version() -> &'static str {
    core::tzdb_version()
}

/// The compatibility preset names.
#[pyfunction]
fn compat_names() -> Vec<&'static str> {
    core::compat_names().to_vec()
}

#[pymodule(gil_used = false)]
fn _occur(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySet>()?;
    m.add_class::<PyValues>()?;
    m.add_class::<PyRevValues>()?;
    m.add_class::<PyInstances>()?;
    m.add_function(wrap_pyfunction!(rule_to_text, m)?)?;
    m.add_function(wrap_pyfunction!(to_jcal, m)?)?;
    m.add_function(wrap_pyfunction!(from_jcal, m)?)?;
    m.add_function(wrap_pyfunction!(to_xcal, m)?)?;
    m.add_function(wrap_pyfunction!(from_xcal, m)?)?;
    m.add_function(wrap_pyfunction!(tzdb_version, m)?)?;
    m.add_function(wrap_pyfunction!(compat_names, m)?)?;
    m.add(
        "DEFAULT_COLLECTION_LIMIT",
        occur_bindings_core::DEFAULT_COLLECTION_LIMIT,
    )?;
    m.add(
        "DEFAULT_STEP_BUDGET",
        occur_bindings_core::DEFAULT_STEP_BUDGET,
    )?;
    Ok(())
}
