// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The shared Rust layer of Occur's language bindings (end state, section
//! 4; build step 6). Internal to this workspace and never published.
//!
//! Every binding (Python, JavaScript and the C ABI)
//! calls this crate instead of `occur` directly, so options, errors,
//! collection limits and the dateutil-style range queries mean the same in
//! every host language:
//!
//! - [`BindingOptions`]: the gap policy and compatibility preset by name,
//!   the step budget, unknown properties, and the collection limit, which
//!   defaults to [`DEFAULT_COLLECTION_LIMIT`].
//! - [`BindingError`] and [`ErrorKind`]: a one-line plain message first,
//!   the property, rule part position and RFC reference in
//!   [`BindingError::details`] (Amendment A-PD 5).
//! - [`Set`]: a recurrence set with `iter`, `iter_rev`, `instances`,
//!   `after` / `before` / `between` with an inclusive flag (as in
//!   python-dateutil), `nth_or_end`, `contains`, `overrides` and `to_text`.
//! - [`Value`]: one instance as plain values (key, local time, offset,
//!   zone name), which each host turns into its own date type.
//! - jCal and xCal codecs for the RECUR value: [`to_jcal`], [`from_jcal`],
//!   [`to_xcal`], [`from_xcal`].
//!
//! Every collecting call (`between`, `iter_rev`) stops at the set's limit;
//! the hosts report a cut-off list instead of returning it silently short.

#![forbid(unsafe_code)]

use occur::Occurrence;
use occur::builder::Rule;
use occur::civil::{Date, DateTime};
use occur::options::{Compat, Options, UnknownProperties};
use occur::query::{EndReason, Nth};
use occur::sets::{Override as CoreOverride, Range, RecurrenceSet, Stamp, parse_dtstart};
use occur::spec::codec::{jcal, xcal};
use occur::tz::GapPolicy;
use std::fmt;
use std::sync::Arc;

pub use occur::options::{DEFAULT_COLLECTION_LIMIT, DEFAULT_STEP_BUDGET};

// ---- errors -----------------------------------------------------------

/// What a binding branches on: the kinds of [`occur::ErrorKind`] plus the
/// two that only the bindings raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// A malformed RRULE or a MUST / MUST NOT violation.
    Rule,
    /// A malformed or mistyped DATE / DATE-TIME value or property.
    Value,
    /// Well-formed input Occur does not support.
    Unsupported,
    /// The operation needs COUNT or UNTIL (for example `iter_rev`).
    Unbounded,
    /// Past the supported range (ADR-0052).
    OutOfRange,
    /// The step budget was spent (ADR-0063).
    StepBudgetExceeded,
    /// A collecting call found more instances than the collection limit.
    LimitExceeded,
    /// A bad argument to a binding: an unknown preset or gap policy name.
    Usage,
}

impl ErrorKind {
    /// A stable lower-case name, the same strings as
    /// [`occur::ErrorKind::as_str`] plus `"limit-exceeded"` and `"usage"`.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::Rule => "rule",
            ErrorKind::Value => "value",
            ErrorKind::Unsupported => "unsupported",
            ErrorKind::Unbounded => "unbounded",
            ErrorKind::OutOfRange => "out-of-range",
            ErrorKind::StepBudgetExceeded => "step-budget-exceeded",
            ErrorKind::LimitExceeded => "limit-exceeded",
            ErrorKind::Usage => "usage",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The detail behind a [`BindingError`]'s one-line message (A-PD 5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    /// The full technical message, RFC and ADR references included (empty
    /// when there is nothing beyond the one line).
    pub message: String,
    /// The iCalendar property the error is about, when known.
    pub property: Option<String>,
    /// The 1-based rule part of an RRULE error, when known.
    pub position: Option<usize>,
    /// The RFC section, when known (`"RFC 5545 §3.3.10"`).
    pub rfc: Option<String>,
}

/// An error as every binding reports it: a kind, one plain line, details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingError {
    kind: ErrorKind,
    message: String,
    details: Details,
}

impl BindingError {
    /// The kind of the error.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// One plain line, without RFC or ADR references.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The property, rule part position, RFC reference and full message.
    pub fn details(&self) -> &Details {
        &self.details
    }

    /// A [`ErrorKind::Usage`] error.
    pub fn usage(message: impl Into<String>) -> BindingError {
        let message = message.into();
        BindingError {
            kind: ErrorKind::Usage,
            details: Details {
                message: message.clone(),
                ..Details::default()
            },
            message,
        }
    }

    /// The [`ErrorKind::LimitExceeded`] error for a collection `limit`.
    pub fn limit(limit: usize) -> BindingError {
        let message =
            format!("more than {limit} instances; narrow the window or raise the limit option");
        BindingError {
            kind: ErrorKind::LimitExceeded,
            details: Details {
                message: message.clone(),
                ..Details::default()
            },
            message,
        }
    }
}

impl fmt::Display for BindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BindingError {}

impl From<occur::Error> for BindingError {
    fn from(e: occur::Error) -> BindingError {
        let kind = match e.kind() {
            occur::ErrorKind::Rule => ErrorKind::Rule,
            occur::ErrorKind::Value => ErrorKind::Value,
            occur::ErrorKind::Unsupported => ErrorKind::Unsupported,
            occur::ErrorKind::Unbounded => ErrorKind::Unbounded,
            occur::ErrorKind::OutOfRange => ErrorKind::OutOfRange,
            occur::ErrorKind::StepBudgetExceeded => ErrorKind::StepBudgetExceeded,
            // A kind added to `occur` later reads as a value error until
            // the bindings learn it.
            _ => ErrorKind::Value,
        };
        let d = e.details();
        let details = Details {
            message: if d.message.is_empty() {
                e.to_string()
            } else {
                d.message.to_string()
            },
            property: d.property.map(String::from),
            position: d.position,
            rfc: d.rfc.clone(),
        };
        BindingError {
            kind,
            message: e.to_string(),
            details,
        }
    }
}

/// The result type of this crate.
pub type Result<T> = std::result::Result<T, BindingError>;

// ---- options ----------------------------------------------------------

/// Options as the bindings take them: names instead of Rust enums, and a
/// collection limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingOptions {
    compat: Option<String>,
    gap: Option<GapPolicy>,
    step_budget: Option<u64>,
    limit: usize,
    ignore_unknown: bool,
}

impl Default for BindingOptions {
    fn default() -> BindingOptions {
        BindingOptions {
            compat: None,
            gap: None,
            step_budget: None,
            limit: DEFAULT_COLLECTION_LIMIT,
            ignore_unknown: false,
        }
    }
}

impl BindingOptions {
    /// The defaults: strict, gaps shifted, the default step budget and
    /// [`DEFAULT_COLLECTION_LIMIT`].
    pub fn new() -> BindingOptions {
        BindingOptions::default()
    }

    /// A compatibility preset by name (`strict`, `libical`, `dateutil`,
    /// `rust-rrule`, `rrule-js`, `shipmonk`, `rfc8984`; see
    /// [`Compat::from_name`]).
    pub fn with_compat(mut self, name: &str) -> Result<BindingOptions> {
        if Compat::from_name(name).is_none() {
            return Err(BindingError::usage(format!(
                "unknown compat preset '{name}' (one of: {})",
                Compat::NAMES.join(", ")
            )));
        }
        self.compat = Some(name.to_ascii_lowercase().replace('_', "-"));
        Ok(self)
    }

    /// The DST gap policy by name, `shift` or `skip`, applied on top of
    /// the preset (as the command line's `--gap`).
    pub fn with_gap(mut self, name: &str) -> Result<BindingOptions> {
        self.gap = Some(match name {
            "shift" => GapPolicy::Shift,
            "skip" => GapPolicy::Skip,
            g => {
                return Err(BindingError::usage(format!(
                    "unknown gap policy '{g}' (shift or skip)"
                )));
            }
        });
        Ok(self)
    }

    /// The step budget (ADR-0063).
    pub fn with_step_budget(mut self, steps: u64) -> BindingOptions {
        self.step_budget = Some(steps);
        self
    }

    /// The most instances a collecting call returns before it reports
    /// [`ErrorKind::LimitExceeded`].
    pub fn with_limit(mut self, limit: usize) -> BindingOptions {
        self.limit = limit;
        self
    }

    /// Skip unknown properties instead of rejecting them.
    pub fn with_ignore_unknown(mut self, on: bool) -> BindingOptions {
        self.ignore_unknown = on;
        self
    }

    /// The preset name, `strict` when none was given.
    pub fn compat(&self) -> &str {
        self.compat.as_deref().unwrap_or("strict")
    }

    /// The collection limit.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The `occur` options these stand for, with every RFC 7529 calendar
    /// of `occur-icu` installed.
    pub fn to_options(&self) -> Options {
        let compat = self
            .compat
            .as_deref()
            .and_then(Compat::from_name)
            .unwrap_or_else(Compat::strict);
        let mut o = Options::default()
            .with_calendars(Arc::new(occur_icu::IcuCalendars::new()))
            .with_compat(compat);
        if let Some(g) = self.gap {
            o = o.with_gap(g);
        }
        if let Some(s) = self.step_budget {
            o = o.with_step_budget(s);
        }
        if self.ignore_unknown {
            o = o.with_unknown_properties(UnknownProperties::Ignore);
        }
        o
    }
}

// ---- values -----------------------------------------------------------

/// The value type of a set or an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// `VALUE=DATE`: an all-day date.
    Date,
    /// A floating local time.
    Floating,
    /// A UTC time.
    Utc,
    /// A local time in a named zone.
    Zoned,
}

impl ValueKind {
    /// `"date"`, `"floating"`, `"utc"` or `"zoned"`.
    pub fn as_str(self) -> &'static str {
        match self {
            ValueKind::Date => "date",
            ValueKind::Floating => "floating",
            ValueKind::Utc => "utc",
            ValueKind::Zoned => "zoned",
        }
    }

    /// True for UTC and zoned values, whose keys are Unix seconds.
    pub fn is_absolute(self) -> bool {
        matches!(self, ValueKind::Utc | ValueKind::Zoned)
    }
}

/// One instance as plain values.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Value {
    /// [`Occurrence::key`]: Unix seconds for UTC and zoned values, civil
    /// seconds since 1970 for dates and floating times.
    pub key: i64,
    /// The value type.
    pub kind: ValueKind,
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// The UTC offset in seconds (0 for UTC, `None` for dates and
    /// floating times).
    pub offset: Option<i32>,
    /// The IANA name of a zoned value's zone, when it has one.
    pub zone: Option<String>,
}

impl Value {
    /// The plain values of an occurrence.
    pub fn from_occurrence(o: &Occurrence) -> Value {
        let kind = match o {
            Occurrence::Date(_) => ValueKind::Date,
            Occurrence::Utc(_) => ValueKind::Utc,
            Occurrence::Zoned(_) => ValueKind::Zoned,
            _ => ValueKind::Floating,
        };
        let zone = match o {
            Occurrence::Zoned(z) => z.time_zone().iana_name().map(String::from),
            _ => None,
        };
        let l = o.local();
        Value {
            key: o.key(),
            kind,
            year: l.date().year(),
            month: l.date().month(),
            day: l.date().day(),
            hour: l.hour(),
            minute: l.minute(),
            second: l.second(),
            offset: o.offset_seconds(),
            zone,
        }
    }

    fn of_stamp(s: &Stamp) -> Result<Value> {
        Ok(Value::from_occurrence(&s.to_occurrence()?))
    }
}

impl fmt::Display for Value {
    /// RFC 3339 style, as [`Occurrence`]'s `Display`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)?;
        if self.kind == ValueKind::Date {
            return Ok(());
        }
        write!(f, "T{:02}:{:02}:{:02}", self.hour, self.minute, self.second)?;
        match (self.kind, self.offset) {
            (ValueKind::Utc, _) => f.write_str("Z"),
            (ValueKind::Zoned, Some(off)) => {
                let sign = if off < 0 { '-' } else { '+' };
                let a = off.unsigned_abs();
                write!(f, "{sign}{:02}:{:02}", a / 3600, a % 3600 / 60)?;
                if a % 60 != 0 {
                    write!(f, ":{:02}", a % 60)?;
                }
                write!(f, "[{}]", self.zone.as_deref().unwrap_or("?"))
            }
            _ => Ok(()),
        }
    }
}

/// One member of a set with the RECURRENCE-ID that identifies it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Instance {
    /// When it starts (after any override).
    pub start: Value,
    /// Its start before any override.
    pub recurrence_id: Value,
}

impl Instance {
    fn from_core(i: occur::sets::Instance) -> Instance {
        let (s, r) = i.into_parts();
        Instance {
            start: Value::from_occurrence(&s),
            recurrence_id: Value::from_occurrence(&r),
        }
    }
}

/// A rescheduled or cancelled instance of a set (ADR-0037).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Override {
    /// The RECURRENCE-ID it replaces.
    pub recurrence_id: Value,
    /// The new start, or `None` for a cancelled instance.
    pub start: Option<Value>,
    /// `RANGE=THISANDFUTURE`.
    pub this_and_future: bool,
}

/// [`Set::nth_or_end`]'s answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NthOrEnd {
    /// The instance.
    Instance(Value),
    /// The set ends first, for this reason (`count`, `until`,
    /// `range-end`, `empty-span`, `exhausted`).
    End(&'static str),
    /// Every RRULE has COUNT and the index is past their bound (ADR-0063).
    Beyond(u64),
}

/// What a collecting call returns: at most the limit, and whether more
/// instances were left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collected {
    /// The instances, in order.
    pub values: Vec<Value>,
    /// True when the window held more than the limit.
    pub truncated: bool,
}

impl Collected {
    /// The values, or [`ErrorKind::LimitExceeded`] when some were cut.
    pub fn into_result(self, limit: usize) -> Result<Vec<Value>> {
        if self.truncated {
            Err(BindingError::limit(limit))
        } else {
            Ok(self.values)
        }
    }
}

/// [`Set::between_instances`]'s answer: at most the limit, and whether
/// more instances were left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectedInstances {
    /// The instances, in order.
    pub instances: Vec<Instance>,
    /// True when the window held more than the limit.
    pub truncated: bool,
}

impl CollectedInstances {
    /// The instances, or [`ErrorKind::LimitExceeded`] when some were cut.
    pub fn into_result(self, limit: usize) -> Result<Vec<Instance>> {
        if self.truncated {
            Err(BindingError::limit(limit))
        } else {
            Ok(self.instances)
        }
    }
}

// ---- the set ----------------------------------------------------------

/// A recurrence set with the binding options it was built with.
#[derive(Clone, Debug)]
pub struct Set {
    inner: RecurrenceSet,
    options: BindingOptions,
}

/// Forward iteration over a [`Set`]: plain values, and why the set ended.
#[derive(Debug)]
pub struct Values(occur::query::Iter);

impl Iterator for Values {
    type Item = Value;
    fn next(&mut self) -> Option<Value> {
        self.0.next().map(|o| Value::from_occurrence(&o))
    }
}

impl Values {
    /// Why the set ended, once `next` has returned `None`.
    pub fn end_reason(&self) -> Option<&'static str> {
        self.0.end_reason().map(EndReason::as_str)
    }

    /// Up to `n` more values (for hosts that fetch in batches).
    pub fn take_batch(&mut self, n: usize) -> Vec<Value> {
        self.by_ref().take(n).collect()
    }
}

/// Forward iteration with RECURRENCE-IDs.
#[derive(Debug)]
pub struct Instances(occur::query::Instances);

impl Iterator for Instances {
    type Item = Instance;
    fn next(&mut self) -> Option<Instance> {
        self.0.next().map(Instance::from_core)
    }
}

impl Instances {
    /// Up to `n` more instances.
    pub fn take_batch(&mut self, n: usize) -> Vec<Instance> {
        self.by_ref().take(n).collect()
    }
}

/// Reverse iteration over a bounded [`Set`].
#[derive(Debug)]
pub struct RevValues(occur::query::RevIter);

impl Iterator for RevValues {
    type Item = Value;
    fn next(&mut self) -> Option<Value> {
        self.0.next().map(|o| Value::from_occurrence(&o))
    }
}

impl RevValues {
    /// Up to `n` more values.
    pub fn take_batch(&mut self, n: usize) -> Vec<Value> {
        self.by_ref().take(n).collect()
    }
}

fn check_one_line(rule: &str) -> Result<()> {
    if rule.contains(['\r', '\n']) {
        // The same error `occur::parse` gives: it rejects a rule of more
        // than one line once the (valid) start is read.
        return Err(match occur::parse(rule, "20000101T000000") {
            Err(e) => e.into(),
            Ok(_) => BindingError::usage("the rule has more than one line"),
        });
    }
    Ok(())
}

impl Set {
    /// Parse content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE).
    pub fn parse(text: &str, options: &BindingOptions) -> Result<Set> {
        let inner = RecurrenceSet::parse_with(text, &options.to_options())?;
        Ok(Set {
            inner,
            options: options.clone(),
        })
    }

    /// The Layer 1 call: one RRULE value and its required DTSTART, in any
    /// form [`occur::IntoDtstart`] reads from a string.
    pub fn from_rule(rule: &str, dtstart: &str, options: &BindingOptions) -> Result<Set> {
        check_one_line(rule)?;
        let opts = options.to_options();
        let start = parse_dtstart(dtstart)?;
        let rule = Rule::parse_with(rule, &opts)?;
        let inner = RecurrenceSet::from_parts(start, vec![rule], vec![], vec![], vec![], opts)?;
        Ok(Set {
            inner,
            options: options.clone(),
        })
    }

    /// Add an override. Values are DTSTART-style strings
    /// (`TZID=Europe/Berlin:20260105T090000`, `20260105T090000Z`, ...);
    /// `start` is `None` to cancel the instance.
    pub fn with_override(
        self,
        recurrence_id: &str,
        start: Option<&str>,
        this_and_future: bool,
    ) -> Result<Set> {
        let rid = parse_dtstart(recurrence_id)?;
        let o = match start {
            None => CoreOverride::cancelled(rid),
            Some(s) => {
                let range = if this_and_future {
                    Range::ThisAndFuture
                } else {
                    Range::ThisInstance
                };
                CoreOverride::new(rid, parse_dtstart(s)?, range)
            }
        };
        Ok(Set {
            inner: self.inner.with_override(o)?,
            options: self.options,
        })
    }

    /// The `occur` set.
    pub fn inner(&self) -> &RecurrenceSet {
        &self.inner
    }

    /// The binding options.
    pub fn options(&self) -> &BindingOptions {
        &self.options
    }

    /// The compatibility preset name.
    pub fn compat(&self) -> &str {
        self.options.compat()
    }

    /// The step budget in force.
    pub fn step_budget(&self) -> u64 {
        self.inner.options().step_budget()
    }

    /// The collection limit.
    pub fn limit(&self) -> usize {
        self.options.limit
    }

    /// DTSTART's value type.
    pub fn kind(&self) -> ValueKind {
        match self.inner.dtstart() {
            Stamp::Date(_) => ValueKind::Date,
            Stamp::Utc(_) => ValueKind::Utc,
            Stamp::Zoned(..) => ValueKind::Zoned,
            _ => ValueKind::Floating,
        }
    }

    /// DTSTART as a value.
    pub fn dtstart(&self) -> Result<Value> {
        Value::of_stamp(self.inner.dtstart())
    }

    /// The set in order.
    pub fn iter(&self) -> Result<Values> {
        Ok(Values(self.inner.iter()?))
    }

    /// The set in order with RECURRENCE-IDs.
    pub fn instances(&self) -> Result<Instances> {
        Ok(Instances(self.inner.instances()?))
    }

    /// The set in descending order; needs COUNT or UNTIL on every RRULE.
    pub fn iter_rev(&self) -> Result<RevValues> {
        Ok(RevValues(self.inner.iter_rev()?))
    }

    /// The first instance after `key` (at or after it when `inclusive`).
    pub fn after(&self, key: i64, inclusive: bool) -> Result<Option<Value>> {
        let lo = if inclusive {
            key
        } else {
            key.saturating_add(1)
        };
        let hi = self.key_end();
        if lo >= hi {
            return Ok(None);
        }
        let v = self.inner.between_keys_limited(lo, hi, 1)?;
        Ok(v.first().map(Value::from_occurrence))
    }

    /// The last instance before `key` (at or before it when `inclusive`).
    pub fn before(&self, key: i64, inclusive: bool) -> Result<Option<Value>> {
        let end = if inclusive {
            key.saturating_add(1)
        } else {
            key
        };
        let stamp = self.stamp_at(end);
        let mut it = self.inner.iter_rev_from(&stamp)?;
        Ok(it.next().map(|o| Value::from_occurrence(&o)))
    }

    /// The instances between `lo` and `hi`: `lo < key < hi`, or
    /// `lo <= key <= hi` when `inclusive` (python-dateutil's `between`).
    /// At most the collection limit; `truncated` says whether more were
    /// left out.
    pub fn between(&self, lo: i64, hi: i64, inclusive: bool) -> Result<Collected> {
        let (lo, hi) = if inclusive {
            (lo, hi.saturating_add(1))
        } else {
            (lo.saturating_add(1), hi)
        };
        self.between_half_open(lo, hi)
    }

    /// The instances with `lo <= key < hi` (Occur's own `between`), at
    /// most the collection limit.
    pub fn between_half_open(&self, lo: i64, hi: i64) -> Result<Collected> {
        let limit = self.options.limit;
        let mut values: Vec<Value> = self
            .inner
            .between_keys_limited(lo, hi, limit.saturating_add(1))?
            .iter()
            .map(Value::from_occurrence)
            .collect();
        let truncated = values.len() > limit;
        values.truncate(limit);
        Ok(Collected { values, truncated })
    }

    /// The instances with `lo <= key < hi` and their RECURRENCE-IDs (end
    /// state, build step 8, for the C ABI's `occur_set_between_instances`),
    /// at most the collection limit; `truncated` says whether more were
    /// left out.
    pub fn between_instances(&self, lo: i64, hi: i64) -> Result<CollectedInstances> {
        let limit = self.options.limit;
        if hi <= lo {
            return Ok(CollectedInstances {
                instances: Vec::new(),
                truncated: false,
            });
        }
        let (a, b) = (self.stamp_at(lo), self.stamp_at(hi));
        let mut instances: Vec<Instance> = self
            .inner
            .between_instances_limited(&a, &b, limit.saturating_add(1))?
            .into_iter()
            .map(Instance::from_core)
            .collect();
        let truncated = instances.len() > limit;
        instances.truncate(limit);
        Ok(CollectedInstances {
            instances,
            truncated,
        })
    }

    /// The whole set in descending order, at most the collection limit.
    pub fn collect_rev(&self) -> Result<Collected> {
        let limit = self.options.limit;
        let mut values = self
            .iter_rev()?
            .take(limit.saturating_add(1))
            .collect::<Vec<_>>();
        let truncated = values.len() > limit;
        values.truncate(limit);
        Ok(Collected { values, truncated })
    }

    /// The `n`-th instance (0-based), or `None` past the end.
    pub fn nth(&self, n: u64) -> Result<Option<Value>> {
        Ok(self.inner.nth(n)?.as_ref().map(Value::from_occurrence))
    }

    /// The `n`-th instance or why the set ends first (ADR-0052).
    pub fn nth_or_end(&self, n: u64) -> Result<NthOrEnd> {
        Ok(match self.inner.nth_or_end(n)? {
            Nth::Instance(o) => NthOrEnd::Instance(Value::from_occurrence(&o)),
            Nth::End(why) => NthOrEnd::End(why.as_str()),
            Nth::Beyond { bound } => NthOrEnd::Beyond(bound),
            // A variant added to `occur` later: no instance.
            _ => NthOrEnd::End("exhausted"),
        })
    }

    /// Why the set ends (within the step budget).
    pub fn end_reason(&self) -> Result<&'static str> {
        Ok(self.inner.end_reason()?.as_str())
    }

    /// True when an instance starts exactly at `key`.
    pub fn contains(&self, key: i64) -> Result<bool> {
        Ok(self
            .inner
            .between_keys_limited(key, key.saturating_add(1), 1)?
            .iter()
            .any(|o| o.key() == key))
    }

    /// The overrides, in the order they were added.
    pub fn overrides(&self) -> Result<Vec<Override>> {
        self.inner
            .overrides()
            .iter()
            .map(|o| {
                Ok(Override {
                    recurrence_id: Value::of_stamp(o.recurrence_id())?,
                    start: o.start().map(Value::of_stamp).transpose()?,
                    this_and_future: o.range() == Range::ThisAndFuture,
                })
            })
            .collect()
    }

    /// The RRULEs in English (English only; the wording may change). One
    /// string per RRULE.
    pub fn to_text(&self) -> Vec<String> {
        self.inner.rrules().iter().map(Rule::to_text).collect()
    }

    /// The set as content lines (DTSTART, RRULE, RDATE, EXDATE).
    pub fn to_ics_lines(&self) -> Result<Vec<String>> {
        Ok(self.inner.to_ics_lines()?)
    }

    /// The query stamp at `key` for a set of this kind, clamped to the
    /// supported range. Date keys are whole days, so a key inside a day
    /// stands for the next midnight (the first date key at or after it).
    fn stamp_at(&self, key: i64) -> Stamp {
        let key = key.clamp(self.key_start(), self.key_end());
        match self.kind() {
            ValueKind::Date => Stamp::Date(Date::from_days(
                key.div_euclid(86_400) + i64::from(key.rem_euclid(86_400) != 0),
            )),
            ValueKind::Floating => Stamp::Floating(DateTime::from_civil_seconds(key)),
            ValueKind::Utc | ValueKind::Zoned => Stamp::Utc(DateTime::from_civil_seconds(key)),
        }
    }

    fn key_start(&self) -> i64 {
        // 0001-01-01T00:00:00, the start of the civil range.
        Date::new(1, 1, 1).map_or(i64::MIN, |d| DateTime::midnight(d).civil_seconds())
    }

    fn key_end(&self) -> i64 {
        if self.kind().is_absolute() {
            occur::spec::range::max_instant().saturating_add(1)
        } else {
            occur::spec::range::MAX_CIVIL
                .civil_seconds()
                .saturating_add(1)
        }
    }
}

// ---- codecs and text --------------------------------------------------

/// An RRULE value in English (English only; the wording may change).
pub fn rule_to_text(rule: &str) -> Result<String> {
    Ok(Rule::parse(rule)?.to_text())
}

/// The value a DTSTART-style string stands for
/// (`TZID=Europe/Berlin:20260105T090000`, `20260105T090000Z`,
/// `VALUE=DATE:20260105`, ...): its key, kind and local fields, the same
/// key an instance at that time has (end state, build step 8, for the C
/// ABI's `occur_parse_key`).
pub fn parse_key(value: &str) -> Result<Value> {
    Value::of_stamp(&parse_dtstart(value)?)
}

/// The jCal (RFC 7265) form of an RRULE value.
pub fn to_jcal(rule: &str) -> Result<String> {
    Ok(jcal::to_jcal(rule)?)
}

/// An RRULE value from its jCal form.
pub fn from_jcal(json: &str) -> Result<String> {
    Ok(jcal::from_jcal(json)?)
}

/// The xCal (RFC 6321) form of an RRULE value.
pub fn to_xcal(rule: &str) -> Result<String> {
    Ok(xcal::to_xcal(rule)?)
}

/// An RRULE value from its xCal form.
pub fn from_xcal(xml: &str) -> Result<String> {
    Ok(xcal::from_xcal(xml)?)
}

/// The IANA tzdb version bundled into this build (ADR-0053).
pub fn tzdb_version() -> &'static str {
    occur::tz::tzdb_version()
}

/// The compatibility preset names.
pub fn compat_names() -> &'static [&'static str] {
    &Compat::NAMES
}

#[cfg(test)]
mod tests;
