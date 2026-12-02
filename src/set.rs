// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The recurrence set (RFC 5545 §3.8.5.3): DTSTART + RRULE + RDATE −
//! EXDATE, with RECURRENCE-ID overrides (§3.8.4.4, §3.2.13) and the access
//! API (ADR-0036).

// ADR-0061: no silent narrowing or sign change in the walks; a cast that
// is justified carries an `#[allow]` with its reason.
#![deny(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::calendar::{self, BuiltinCalendars, CalendarProvider};
use crate::civil::{Date, DateTime};
use crate::cursor::{Cursor, Gen, RevCursor};
use crate::error::Error;
use crate::oracle;
use crate::plan::{GapPolicy, Plan};
use crate::range::{self, EndReason};
use crate::rule::Rule;
use crate::steps::Meter;
use crate::tz::{self, Zones};
use crate::value::{self, Kind, Occurrence, Stamp};
use crate::vtimezone::VTimeZone;
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;
use core::iter::Peekable;

/// A stream of rule occurrences that can say why it ended (ADR-0052).
trait RuleStream: Iterator<Item = Occurrence> {
    /// `Some` once the stream has returned `None`.
    fn end_reason(&self) -> Option<EndReason>;
}

impl RuleStream for Cursor {
    fn end_reason(&self) -> Option<EndReason> {
        Cursor::end_reason(self)
    }
}

/// A finished list of occurrences with the reason it ends.
struct ListStream {
    items: vec::IntoIter<Occurrence>,
    why: EndReason,
}

impl ListStream {
    fn new(items: Vec<Occurrence>, why: EndReason) -> ListStream {
        ListStream {
            items: items.into_iter(),
            why,
        }
    }
}

impl Iterator for ListStream {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        self.items.next()
    }
}

impl RuleStream for ListStream {
    fn end_reason(&self) -> Option<EndReason> {
        (self.items.len() == 0).then_some(self.why)
    }
}

type Streams = Vec<Box<dyn RuleStream>>;

/// The `n`th member of a set, or why the set ends before it (ADR-0052).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Nth {
    Instance(Occurrence),
    /// The set ends before the index, for this reason.
    End(EndReason),
    /// The set has at most `bound` members, so the index has none
    /// (ADR-0063). Answered without walking: every RRULE has COUNT, which
    /// bounds the set, but finding why the set ends (COUNT reached, or the
    /// range or an empty span first) would mean walking up to COUNT
    /// members. [`RecurrenceSet::end_reason`] computes the reason within
    /// the step budget.
    Beyond {
        bound: u64,
    },
}

/// Which expansion strategy to use for the RRULE part (ADR-0011).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Strategy {
    /// Lazy next-occurrence cursor (unbounded; the default).
    Cursor,
    /// Generate-and-filter over every period up to a horizon (bounded).
    Oracle,
}

/// How more than one RRULE is treated (ADR-0038). RFC 5545 §3.8.5.3:
/// "The recurrence set generated with multiple "RRULE" properties is
/// undefined."
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum MultipleRrules {
    /// Reject the input (the default).
    #[default]
    Reject,
    /// Opt-in: the set is the union of every rule's instances, each rule
    /// applying its own COUNT / UNTIL. This is Occur's choice, not RFC 5545.
    Union,
}

/// Parse and expansion options.
#[derive(Clone)]
#[non_exhaustive]
pub struct Options {
    /// Calendar systems for RSCALE (ADR-0030). Default: Gregorian only.
    pub calendars: Arc<dyn CalendarProvider>,
    pub gap: GapPolicy,
    pub multiple_rrules: MultipleRrules,
    /// The most periods one call may visit before it returns
    /// [`Error::StepBudgetExceeded`] (ADR-0063). Applies to every call that
    /// is not a lazy iterator: `nth`, `nth_or_end`, `end_reason`, `between`,
    /// `between_keys`, `contains`, `expand` and the collecting forms of
    /// `iter_rev` / `iter_rev_from`. Default
    /// [`DEFAULT_STEP_BUDGET`](crate::DEFAULT_STEP_BUDGET).
    pub step_budget: u64,
    /// The IANA time-zone database TZIDs are read from. `None` (the
    /// default) is jiff's bundled copy (ADR-0002), whose version
    /// [`tzdb_version`](crate::tzdb_version) reports; a database supplied
    /// here is the caller's to version.
    pub tzdb: Option<jiff::tz::TimeZoneDatabase>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            calendars: Arc::new(BuiltinCalendars),
            gap: GapPolicy::default(),
            multiple_rrules: MultipleRrules::default(),
            step_budget: crate::steps::DEFAULT_STEP_BUDGET,
            tzdb: None,
        }
    }
}

impl Options {
    /// The defaults with RSCALE calendars from `calendars`.
    pub fn with_calendars(mut self, calendars: Arc<dyn CalendarProvider>) -> Options {
        self.calendars = calendars;
        self
    }
    pub fn with_gap(mut self, gap: GapPolicy) -> Options {
        self.gap = gap;
        self
    }
    pub fn with_multiple_rrules(mut self, m: MultipleRrules) -> Options {
        self.multiple_rrules = m;
        self
    }
    pub fn with_step_budget(mut self, steps: u64) -> Options {
        self.step_budget = steps;
        self
    }
    pub fn with_tzdb(mut self, db: jiff::tz::TimeZoneDatabase) -> Options {
        self.tzdb = Some(db);
        self
    }
}

impl core::fmt::Debug for Options {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Options")
            .field("gap", &self.gap)
            .field("multiple_rrules", &self.multiple_rrules)
            .field("step_budget", &self.step_budget)
            .field("tzdb", &self.tzdb.is_some())
            .finish_non_exhaustive()
    }
}

/// The effective range of a RECURRENCE-ID (RFC 5545 §3.2.13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Range {
    /// The single instance (the default range).
    ThisInstance,
    /// `RANGE=THISANDFUTURE`: the instance and all subsequent instances.
    ThisAndFuture,
}

/// A rescheduled instance: an overriding component's RECURRENCE-ID and
/// its new DTSTART (ADR-0037).
/// Build it with [`Override::new`].
#[derive(Clone, Debug)]
pub struct Override {
    pub recurrence_id: Stamp,
    pub start: Stamp,
    pub range: Range,
}

impl Override {
    /// An override that moves the instance identified by `recurrence_id`
    /// to `start`, for that instance alone or, with
    /// [`Range::ThisAndFuture`], for it and every later instance.
    pub fn new(recurrence_id: Stamp, start: Stamp, range: Range) -> Override {
        Override {
            recurrence_id,
            start,
            range,
        }
    }
}

/// One member of the expanded set with the RECURRENCE-ID that identifies
/// it (equal to `start` unless an override moved it).
#[derive(Clone, Debug, PartialEq)]
pub struct Instance {
    pub start: Occurrence,
    pub recurrence_id: Occurrence,
}

/// DTSTART plus RRULE(s), RDATE, EXDATE and overrides.
#[derive(Clone)]
pub struct RecurrenceSet {
    dtstart: Stamp,
    rrules: Vec<Rule>,
    rdates: Vec<Stamp>,
    exdates: Vec<Stamp>,
    overrides: Vec<Override>,
    options: Options,
    /// The step budget of the public call in progress (ADR-0063);
    /// unlimited on every value a caller holds.
    meter: Meter,
}

impl core::fmt::Debug for RecurrenceSet {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RecurrenceSet")
            .field("dtstart", &self.dtstart)
            .field("rrules", &self.rrules)
            .field("rdates", &self.rdates)
            .field("exdates", &self.exdates)
            .field("overrides", &self.overrides)
            .field("options", &self.options)
            .finish()
    }
}

/// Unfold content lines (RFC 5545 §3.1) and drop blank lines.
pub(crate) fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim_end_matches('\r');
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !lines.is_empty() {
            // INVARIANT: guarded by `!lines.is_empty()` just above.
            lines.last_mut().expect("non-empty").push_str(&raw[1..]);
        } else if !raw.trim().is_empty() {
            lines.push(raw.trim().to_string());
        }
    }
    lines
}

impl RecurrenceSet {
    pub fn new(dtstart: Stamp) -> RecurrenceSet {
        RecurrenceSet {
            dtstart,
            rrules: vec![],
            rdates: vec![],
            exdates: vec![],
            overrides: vec![],
            options: Options::default(),
            meter: Meter::unlimited(),
        }
    }

    /// Parse with default options (Gregorian only, Shift, one RRULE).
    pub fn parse(text: &str) -> Result<RecurrenceSet, Error> {
        RecurrenceSet::parse_with(text, &Options::default())
    }

    /// Parse content lines: one DTSTART, RRULE (at most one unless
    /// [`MultipleRrules::Union`]), RDATE and EXDATE lines, and optional
    /// VTIMEZONE blocks for TZIDs that are not IANA names (ADR-0028).
    /// Folded lines are unfolded first (§3.1). Anything else is rejected
    /// (ADR-0029).
    pub fn parse_with(text: &str, options: &Options) -> Result<RecurrenceSet, Error> {
        let lines = unfold(text);
        let mut zones = Zones::with_db(options.tzdb.clone());
        let mut rest: Vec<&String> = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            if lines[i].eq_ignore_ascii_case("BEGIN:VTIMEZONE") {
                let end = lines[i..]
                    .iter()
                    .position(|l| l.eq_ignore_ascii_case("END:VTIMEZONE"))
                    .ok_or_else(|| Error::value("unterminated VTIMEZONE"))?;
                let vtz = VTimeZone::parse_lines(&lines[i + 1..i + end])?;
                // ADR-0028: an IANA name wins; a VTIMEZONE with an IANA TZID
                // is accepted and ignored.
                if zones.lookup_iana(vtz.tzid.trim_start_matches('/')).is_err() {
                    zones.insert(&vtz.tzid, vtz.compile()?);
                }
                i += end + 1;
            } else {
                rest.push(&lines[i]);
                i += 1;
            }
        }
        let mut dtstart = None;
        let mut rrules = vec![];
        let mut rdates = vec![];
        let mut exdates = vec![];
        for l in rest {
            let name = l
                .split([';', ':'])
                .next()
                .unwrap_or("")
                .to_ascii_uppercase();
            match name.as_str() {
                "DTSTART" => {
                    if dtstart.is_some() {
                        return Err(Error::value("more than one DTSTART"));
                    }
                    dtstart = Some(value::parse_single(l, "DTSTART", &zones)?);
                }
                "RRULE" => {
                    let v = l.split_once(':').map(|(_, v)| v).unwrap_or("");
                    rrules.push(Rule::parse(v)?);
                }
                "RDATE" => rdates.extend(value::parse_date_list_in(l, "RDATE", &zones)?),
                "EXDATE" => exdates.extend(value::parse_date_list_in(l, "EXDATE", &zones)?),
                other => {
                    return Err(Error::value(format!(
                        "unsupported property '{other}' (only DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE)"
                    )));
                }
            }
        }
        let dtstart = dtstart.ok_or_else(|| Error::value("DTSTART is required"))?;
        let set = RecurrenceSet {
            dtstart,
            rrules,
            rdates,
            exdates,
            overrides: vec![],
            options: options.clone(),
            meter: Meter::unlimited(),
        };
        set.check()?;
        Ok(set)
    }

    pub fn with_options(mut self, options: Options) -> Result<Self, Error> {
        self.options = options;
        self.check()?;
        Ok(self)
    }
    pub fn with_rrule(mut self, rule: Rule) -> Result<Self, Error> {
        self.rrules.push(rule);
        self.check()?;
        Ok(self)
    }
    pub fn with_rdate(mut self, s: Stamp) -> Result<Self, Error> {
        self.rdates.push(s);
        self.check()?;
        Ok(self)
    }
    pub fn with_exdate(mut self, s: Stamp) -> Result<Self, Error> {
        self.exdates.push(s);
        self.check()?;
        Ok(self)
    }
    /// Change the DST-gap policy (ADR-0005).
    pub fn with_gap_policy(mut self, gap: GapPolicy) -> Self {
        self.options.gap = gap;
        self
    }

    /// Add a RECURRENCE-ID override (ADR-0037). The RECURRENCE-ID must
    /// have DTSTART's value type (§3.8.4.4 "MUST have the same value type")
    /// and must identify an instance of the set as it stands without
    /// overrides; otherwise this is an error.
    pub fn with_override(mut self, o: Override) -> Result<Self, Error> {
        let k = self.dtstart.kind();
        if !k.compatible(&o.recurrence_id.kind()) || !k.compatible(&o.start.kind()) {
            return Err(Error::value(
                "RECURRENCE-ID and the override's DTSTART MUST have the value type of DTSTART (§3.8.4.4)",
            ));
        }
        if matches!(k, Kind::Date) != matches!(o.start, Stamp::Date(_)) {
            return Err(Error::value(
                "override DTSTART value type differs from DTSTART",
            ));
        }
        let rid = o.recurrence_id.to_occurrence()?.key();
        if !self.base_contains(rid)? {
            return Err(Error::value(format!(
                "RECURRENCE-ID {:?} does not identify an instance of the set",
                o.recurrence_id
            )));
        }
        self.overrides
            .retain(|x| x.recurrence_id.to_occurrence().map(|r| r.key()) != Ok(rid));
        self.overrides.push(o);
        Ok(self)
    }

    /// The options this set was parsed or built with.
    pub fn options(&self) -> &Options {
        &self.options
    }
    pub fn gap_policy(&self) -> GapPolicy {
        self.options.gap
    }
    pub fn dtstart(&self) -> &Stamp {
        &self.dtstart
    }
    pub fn rrules(&self) -> &[Rule] {
        &self.rrules
    }

    /// The last Gregorian date an RRULE's RSCALE calendar can represent,
    /// when that is earlier than 9999-12-31: the date where the set's range
    /// ends for that rule (ADR-0052, ADR-0059). The earliest such date over
    /// the set's rules, or `None` when every rule uses the Gregorian range.
    /// Found by bisection over `Calendar::date_from_days`, so it holds for
    /// any calendar implementation, not only ICU4X's year 9999.
    pub fn calendar_range_end(&self) -> Result<Option<Date>, Error> {
        let top = range::MAX_CIVIL.date.days();
        let mut end: Option<i64> = None;
        for plan in self.plans()? {
            let cal = plan.spec.cal.as_ref();
            if cal.date_from_days(top).is_ok() {
                continue;
            }
            // S6: DTSTART may lie past the calendar's last day (Hebrew from
            // 7000-01-01); search back from it for a representable day.
            let Some(lo0) = representable_at_or_before(cal, plan.spec.start.date.days().min(top))
            else {
                continue;
            };
            // Invariant: lo representable, hi not.
            let (mut lo, mut hi) = (lo0, top);
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if cal.date_from_days(mid).is_ok() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            end = Some(end.map_or(lo, |e| e.min(lo)));
        }
        Ok(end.map(Date::from_days))
    }
    pub fn rrule(&self) -> Option<&Rule> {
        self.rrules.first()
    }

    /// ADR-0013: RDATE and EXDATE must have DTSTART's value type: DATE with
    /// DATE, floating with floating, and UTC or zoned with UTC or zoned
    /// (those are matched by instant). RFC 5545 does not require this for
    /// RDATE; Occur rejects mismatches rather than guess.
    fn check(&self) -> Result<(), Error> {
        let k = self.dtstart.kind();
        for (what, list) in [("RDATE", &self.rdates), ("EXDATE", &self.exdates)] {
            for v in list {
                if !k.compatible(&v.kind()) {
                    return Err(Error::value(format!(
                        "{what} value {v:?} does not match the value type of DTSTART"
                    )));
                }
            }
        }
        if self.rrules.len() > 1 && self.options.multiple_rrules == MultipleRrules::Reject {
            // ADR-0038, §3.8.5.3: "The recurrence set generated with multiple
            // "RRULE" properties is undefined."
            return Err(Error::rule(
                "more than one RRULE is undefined (§3.8.5.3); opt in with MultipleRrules::Union",
            ));
        }
        self.plans()?;
        Ok(())
    }

    fn plans(&self) -> Result<Vec<Plan>, Error> {
        self.rrules
            .iter()
            .map(|r| {
                let cal = match &r.rscale {
                    None => Arc::new(calendar::Gregorian) as Arc<dyn calendar::Calendar>,
                    Some(name) => calendar::resolve(name, self.options.calendars.as_ref())?,
                };
                let mut p = Plan::new(r, &self.dtstart, self.options.gap, cal)?;
                p.meter = self.meter.clone();
                Ok(p)
            })
            .collect()
    }

    fn counted(&self) -> bool {
        self.rrules.iter().any(|r| r.count.is_some())
    }

    fn bounded(&self) -> bool {
        self.rrules
            .iter()
            .all(|r| r.count.is_some() || r.until.is_some())
    }

    /// Key of a query value, which must be comparable with DTSTART.
    fn key_of(&self, s: &Stamp) -> Result<i64, Error> {
        if !self.dtstart.kind().compatible(&s.kind()) {
            return Err(Error::value(
                "query value does not match the value type of DTSTART",
            ));
        }
        Ok(s.to_occurrence()?.key())
    }

    // ---- base set (no overrides) --------------------------------------

    fn rule_streams(
        &self,
        strategy: Strategy,
        horizon: Option<DateTime>,
    ) -> Result<Streams, Error> {
        let plans = self.plans()?;
        if plans.is_empty() {
            return Ok(vec![Box::new(ListStream::new(
                vec![self.dtstart.to_occurrence()?],
                EndReason::Exhausted,
            ))]);
        }
        Ok(plans
            .into_iter()
            .map(|p| -> Box<dyn RuleStream> {
                match (strategy, horizon) {
                    (Strategy::Oracle, Some(h)) => {
                        let (v, why) = oracle::expand(&p, h);
                        Box::new(ListStream::new(v, why))
                    }
                    _ => Box::new(Cursor::new(p)),
                }
            })
            .collect())
    }

    /// Rule streams starting near `lo_key`. A rule with COUNT starts there
    /// only when the number of its instances before that period is known in
    /// closed form (ADR-0063, B6); otherwise it starts at DTSTART.
    fn rule_streams_from(&self, lo_key: i64) -> Result<Streams, Error> {
        let plans = self.plans()?;
        if plans.is_empty() {
            return Ok(vec![Box::new(ListStream::new(
                vec![self.dtstart.to_occurrence()?],
                EndReason::Exhausted,
            ))]);
        }
        Ok(plans
            .into_iter()
            .map(|p| -> Box<dyn RuleStream> {
                let (civil_lo, _) = p.civil_window(lo_key, lo_key);
                // ADR-0052: a window past the range starts at the last
                // representable period, which then ends at the range.
                let k0 = Gen::new(p.clone()).last_index_at_or_before(civil_lo) - 1;
                if p.count.is_none() {
                    return Box::new(Cursor::starting_at(p, k0, false));
                }
                match crate::access::instances_before_period(&p, k0) {
                    Some(before) if k0 >= 1 => Box::new(Cursor::starting_counted(p, k0, before)),
                    _ => Box::new(Cursor::new(p)),
                }
            })
            .collect())
    }

    fn merge_base(&self, streams: Streams) -> Result<SetIter, Error> {
        SetIter::new(streams, &self.rdates, &self.exdates)
    }

    fn base_iter(&self) -> Result<SetIter, Error> {
        self.merge_base(self.rule_streams(Strategy::Cursor, None)?)
    }

    /// Base instances with key in `[lo, hi)`.
    fn base_between(&self, lo: i64, hi: i64) -> Result<Vec<Occurrence>, Error> {
        let streams = self.rule_streams_from(lo)?;
        Ok(self
            .merge_base(streams)?
            .skip_while(|o| o.key() < lo)
            .take_while(|o| o.key() < hi)
            .collect())
    }

    fn base_contains(&self, key: i64) -> Result<bool, Error> {
        Ok(self
            .base_between(key, key.saturating_add(1))?
            .iter()
            .any(|o| o.key() == key))
    }

    // ---- public iteration ----------------------------------------------

    /// The RRULE part alone (DTSTART included; RDATE and EXDATE not
    /// applied), from the cursor strategy. With several RRULEs (opt-in),
    /// their union.
    pub fn rule_occurrences(&self) -> Result<SetIter, Error> {
        SetIter::new(self.rule_streams(Strategy::Cursor, None)?, &[], &[])
    }

    /// Key below which a horizon-bounded oracle expansion is complete.
    ///
    /// The oracle visits the periods that start at or before `horizon`.
    /// With RFC 7529 SKIP=BACKWARD a period can produce a day up to one day
    /// before its own start (the last day of the previous month), so a
    /// period starting just after `horizon` can still add an instance
    /// before it; the bound is then one day earlier. Found by a property
    /// test seed (`RSCALE=CHINESE;FREQ=MONTHLY;BYMONTHDAY=-30;SKIP=BACKWARD`).
    pub fn complete_below(&self, horizon: DateTime) -> i64 {
        let back = self
            .rrules
            .iter()
            .any(|r| r.skip == Some(crate::kernels::Skip::Backward));
        let c = horizon.civil_seconds() - if back { 86_400 } else { 0 };
        match self.dtstart.kind() {
            Kind::Zoned(tz) => tz::key_floor(&tz, c),
            _ => c,
        }
    }

    /// The full recurrence set, in order, using the cursor. Once it returns
    /// `None`, [`Iter::end_reason`] says why (ADR-0052).
    pub fn iter(&self) -> Result<Iter, Error> {
        Ok(Iter {
            inner: self.instances()?,
        })
    }

    /// The full set with each instance's RECURRENCE-ID.
    pub fn instances(&self) -> Result<Instances, Error> {
        Ok(Instances {
            inner: if self.overrides.is_empty() {
                InstancesInner::Base(self.base_iter()?)
            } else {
                InstancesInner::Overrides(Box::new(OverrideIter::new(self)?))
            },
        })
    }

    /// The full recurrence set from the chosen strategy, limited to `limit`
    /// instances. The oracle is bounded: only occurrences with key below
    /// [`complete_below`](Self::complete_below)`(horizon)` are returned.
    /// Overrides are not applied here; this is the strategy-comparison
    /// entry point.
    pub fn expand(
        &self,
        strategy: Strategy,
        horizon: DateTime,
        limit: usize,
    ) -> Result<Vec<Occurrence>, Error> {
        let cutoff = self.complete_below(horizon);
        let m = self.metered();
        let r = m
            .rule_streams(strategy, Some(horizon))
            .and_then(|s| m.merge_base(s))
            .map(|it| it.take_while(|o| o.key() <= cutoff).take(limit).collect());
        m.within_budget(r)
    }

    // ---- access API (ADR-0036) -------------------------------------------

    /// Instances whose start lies in `[start, end)`.
    pub fn between(&self, start: &Stamp, end: &Stamp) -> Result<Vec<Occurrence>, Error> {
        let (lo, hi) = (self.key_of(start)?, self.key_of(end)?);
        self.between_keys(lo, hi)
    }

    /// [`between`](Self::between) on [`Occurrence::key`] values (Unix
    /// seconds for UTC and zoned sets, civil seconds since 1970 otherwise).
    ///
    /// Within the step budget (ADR-0063): without COUNT, or with COUNT on a
    /// rule whose closed form counts the instances before the window, and
    /// with overrides that each move one instance, the walk starts at the
    /// window. A THISANDFUTURE override or a COUNT without a closed form
    /// walks from DTSTART.
    pub fn between_keys(&self, lo: i64, hi: i64) -> Result<Vec<Occurrence>, Error> {
        let m = self.metered();
        let r = m.between_keys_inner(lo, hi);
        m.within_budget(r)
    }

    fn between_keys_inner(&self, lo: i64, hi: i64) -> Result<Vec<Occurrence>, Error> {
        if hi <= lo {
            return Ok(vec![]);
        }
        if self.overrides.is_empty() {
            return self.base_between(lo, hi);
        }
        if self
            .overrides
            .iter()
            .all(|o| o.range == Range::ThisInstance)
        {
            // ADR-0063 (B6): each override replaces the base instance at its
            // RECURRENCE-ID and adds its new start, so the window is the base
            // window without the overridden instances plus the overrides
            // that start inside it, in the order OverrideIter uses (start,
            // then RECURRENCE-ID).
            let mut rids = BTreeSet::new();
            let mut v: Vec<(i64, i64, Occurrence)> = Vec::new();
            for o in &self.overrides {
                let rid = o.recurrence_id.to_occurrence()?.key();
                rids.insert(rid);
                let start = o.start.to_occurrence()?;
                let k = start.key();
                if (lo..hi).contains(&k) {
                    v.push((k, rid, start));
                }
            }
            for o in self.base_between(lo, hi)? {
                let k = o.key();
                if !rids.contains(&k) {
                    v.push((k, k, o));
                }
            }
            v.sort_by_key(|(k, rid, _)| (*k, *rid));
            return Ok(v.into_iter().map(|(_, _, o)| o).collect());
        }
        // THISANDFUTURE shifts every later instance: forward iteration up
        // to the window, within the step budget.
        Ok(self
            .iter()?
            .skip_while(|o| o.key() < lo)
            .take_while(|o| o.key() < hi)
            .collect())
    }

    /// A copy whose walks count against a fresh step budget, unless this
    /// value already belongs to a budgeted call (ADR-0063).
    fn metered(&self) -> RecurrenceSet {
        let mut s = self.clone();
        if !s.meter.is_limited() {
            s.meter = Meter::with_budget(self.options.step_budget);
        }
        s
    }

    /// `r`, unless a walk behind it stopped at the step budget.
    fn within_budget<T>(&self, r: Result<T, Error>) -> Result<T, Error> {
        if self.meter.exceeded() {
            return Err(Error::StepBudgetExceeded {
                steps: self.meter.budget(),
            });
        }
        r
    }

    /// True if an instance starts exactly at `t`.
    pub fn contains(&self, t: &Stamp) -> Result<bool, Error> {
        let k = self.key_of(t)?;
        Ok(self
            .between_keys(k, k.saturating_add(1))?
            .iter()
            .any(|o| o.key() == k))
    }

    /// The `n`th instance (0-based). O(1) for the uniform rules listed in
    /// ADR-0036, otherwise forward iteration within the step budget
    /// (ADR-0063). `None` when the set has fewer members;
    /// [`nth_or_end`](Self::nth_or_end) also says why.
    pub fn nth(&self, n: u64) -> Result<Option<Occurrence>, Error> {
        Ok(match self.nth_or_end(n)? {
            Nth::Instance(o) => Some(o),
            Nth::End(_) | Nth::Beyond { .. } => None,
        })
    }

    /// The `n`th instance, or why there is none (ADR-0052, ADR-0063):
    ///
    /// * a uniform rule (ADR-0036) answers in O(1), with the end reason;
    /// * when every RRULE has COUNT and `n` is at or past the members COUNT
    ///   allows, the answer is [`Nth::Beyond`] at once, without walking;
    /// * an index past the set's key span is `Nth::End` with the set's
    ///   [`end_reason`](Self::end_reason);
    /// * anything else walks forward and returns
    ///   [`Error::StepBudgetExceeded`] once
    ///   [`Options::step_budget`] periods have been visited.
    pub fn nth_or_end(&self, n: u64) -> Result<Nth, Error> {
        let m = self.metered();
        let r = m.nth_or_end_inner(n);
        m.within_budget(r)
    }

    fn nth_or_end_inner(&self, n: u64) -> Result<Nth, Error> {
        if let Some(r) = self.nth_closed_form(n)? {
            return Ok(match r {
                Ok(o) => Nth::Instance(o),
                Err(why) => Nth::End(why),
            });
        }
        // ADR-0063 (B1): COUNT bounds the set; an index at or past the bound
        // has no member, decided before any walk.
        if let Some(bound) = self.count_bound()
            && n >= bound
        {
            return Ok(Nth::Beyond { bound });
        }
        // ADR-0061 (B4): members have distinct keys inside a known key
        // span, so an index at or past the span's size has no member.
        if n >= self.max_members()? {
            return Ok(Nth::End(self.end_reason_inner()?));
        }
        let mut it = self.iter()?;
        let mut i: u64 = 0;
        // ADR-0063 (B7): counted in u64, never narrowed to usize.
        loop {
            match it.next() {
                Some(o) if i == n => return Ok(Nth::Instance(o)),
                Some(_) => i += 1,
                // INVARIANT: an iterator that returned `None` has an end reason.
                None => return Ok(Nth::End(it.end_reason().unwrap_or(EndReason::Exhausted))),
            }
        }
    }

    /// The most members a set whose every RRULE has COUNT can have: the
    /// COUNTs, the RDATEs, and one per override (ADR-0063). `None` when a
    /// rule has no COUNT or there is no rule.
    fn count_bound(&self) -> Option<u64> {
        if self.rrules.is_empty() {
            return None;
        }
        let mut b: u64 = 0;
        for r in &self.rrules {
            b = b.saturating_add(u64::from(r.count?));
        }
        let extra = u64::try_from(self.rdates.len() + self.overrides.len()).unwrap_or(u64::MAX);
        Some(b.saturating_add(extra))
    }

    /// Why the set ends, as [`Iter::end_reason`] reports it once the set is
    /// exhausted, within the step budget (ADR-0061, ADR-0063). An unbounded
    /// set ends at the supported range ([`EndReason::RangeEnd`]).
    pub fn end_reason(&self) -> Result<EndReason, Error> {
        let m = self.metered();
        let r = m.end_reason_inner();
        m.within_budget(r)
    }

    /// An upper bound on the number of members (ADR-0061). Base members
    /// have distinct keys (duplicates count once, §3.8.5.3), all between the
    /// smallest of DTSTART and the RDATEs and the largest of the RDATEs and
    /// each rule's range end. Each override replaces at most one base
    /// member or adds one.
    fn max_members(&self) -> Result<u64, Error> {
        let mut lo = self.dtstart.to_occurrence()?.key();
        let mut hi = lo;
        for r in &self.rdates {
            let k = r.to_occurrence()?.key();
            lo = lo.min(k);
            hi = hi.max(k);
        }
        for p in self.plans()? {
            hi = hi.max(p.range_end_key());
        }
        let span = i128::from(hi) - i128::from(lo) + 1;
        let extra = i128::try_from(self.overrides.len()).unwrap_or(i128::MAX);
        Ok(u64::try_from(span.saturating_add(extra)).unwrap_or(u64::MAX))
    }

    /// The reason [`Iter::end_reason`] reports once the set is exhausted,
    /// without walking every member (ADR-0061). Bounded work:
    ///
    /// * a set (or rule) with at most [`END_PROBE`] members is walked;
    /// * a rule with a closed form answers in O(1), COUNT included;
    /// * any other rule without COUNT is walked from its last periods only;
    /// * a rule with COUNT and no closed form is walked up to COUNT members,
    ///   and a set with overrides whose base does not reach the range end
    ///   is walked to its end; both are finite (ADR-0061, residual cost).
    fn end_reason_inner(&self) -> Result<EndReason, Error> {
        let mut it = self.iter()?;
        if it.by_ref().take(END_PROBE).count() < END_PROBE {
            // INVARIANT: an iterator that returned `None` has an end reason.
            return Ok(it.end_reason().unwrap_or(EndReason::Exhausted));
        }
        let mut reasons = Vec::new();
        for p in self.plans()? {
            reasons.push(rule_end_reason(p));
            if self.meter.exceeded() {
                return Ok(EndReason::Exhausted);
            }
        }
        let base = combine_reasons(&reasons);
        if self.overrides.is_empty() || base == EndReason::RangeEnd {
            return Ok(base);
        }
        let mut it = self.iter()?;
        it.by_ref().for_each(drop);
        Ok(it.end_reason().unwrap_or(EndReason::Exhausted))
    }

    /// Whether [`nth`](Self::nth) uses a closed form for this set.
    pub fn nth_is_closed_form(&self) -> bool {
        matches!(self.nth_closed_form(0), Ok(Some(_)))
    }

    fn nth_closed_form(&self, n: u64) -> Result<Option<Result<Occurrence, EndReason>>, Error> {
        if self.rrules.len() != 1
            || !self.rdates.is_empty()
            || !self.exdates.is_empty()
            || !self.overrides.is_empty()
        {
            return Ok(None);
        }
        let plan = self.plans()?.remove(0);
        Ok(crate::access::nth_uniform(&plan, n))
    }

    /// The set in descending order. Needs a bounded set (every RRULE with
    /// COUNT or UNTIL); otherwise use [`iter_rev_from`](Self::iter_rev_from).
    pub fn iter_rev(&self) -> Result<Box<dyn Iterator<Item = Occurrence>>, Error> {
        if !self.bounded() {
            return Err(Error::Unbounded);
        }
        if self.counted() || !self.overrides.is_empty() {
            // ADR-0063: collected forward within the step budget.
            let m = self.metered();
            let r = m.iter().map(|it| it.collect::<Vec<Occurrence>>());
            let mut v = m.within_budget(r)?;
            v.reverse();
            return Ok(Box::new(v.into_iter()));
        }
        self.rev_streams(i64::MAX)
    }

    /// Instances starting strictly before `t`, in descending order.
    pub fn iter_rev_from(&self, t: &Stamp) -> Result<Box<dyn Iterator<Item = Occurrence>>, Error> {
        let k = self.key_of(t)?;
        if self.counted() || !self.overrides.is_empty() {
            // ADR-0063: collected forward within the step budget.
            let m = self.metered();
            let r = m
                .iter()
                .map(|it| it.take_while(|o| o.key() < k).collect::<Vec<Occurrence>>());
            let mut v = m.within_budget(r)?;
            v.reverse();
            return Ok(Box::new(v.into_iter()));
        }
        self.rev_streams(k - 1)
    }

    fn rev_streams(&self, hi: i64) -> Result<Box<dyn Iterator<Item = Occurrence>>, Error> {
        let plans = self.plans()?;
        let mut streams: Vec<Box<dyn Iterator<Item = Occurrence>>> = Vec::new();
        if plans.is_empty() {
            let d = self.dtstart.to_occurrence()?;
            if d.key() <= hi {
                streams.push(Box::new(core::iter::once(d)));
            }
        }
        for p in plans {
            streams.push(Box::new(RevCursor::new(p, hi)));
        }
        let mut r: Vec<Occurrence> = self
            .rdates
            .iter()
            .map(Stamp::to_occurrence)
            .collect::<Result<_, _>>()?;
        r.retain(|o| o.key() <= hi);
        r.sort_by_key(|o| Reverse(o.key()));
        streams.push(Box::new(r.into_iter()));
        let ex: BTreeSet<i64> = self
            .exdates
            .iter()
            .map(|e| e.to_occurrence().map(|o| o.key()))
            .collect::<Result<_, _>>()?;
        Ok(Box::new(MergeDesc::new(streams, ex)))
    }
}

/// The recurrence set in order (DTSTART + RRULE + RDATE − EXDATE, with
/// overrides applied). Once it returns `None`, [`end_reason`](Self::end_reason)
/// says why (ADR-0052).
pub struct Iter {
    inner: Instances,
}

impl Iter {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        self.inner.end_reason()
    }
}

impl Iterator for Iter {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        self.inner.next().map(|i| i.start)
    }
}

/// The set with each instance's RECURRENCE-ID; see [`Iter`].
pub struct Instances {
    inner: InstancesInner,
}

enum InstancesInner {
    Base(SetIter),
    Overrides(Box<OverrideIter>),
}

impl Instances {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        match &self.inner {
            InstancesInner::Base(b) => b.end_reason(),
            InstancesInner::Overrides(o) => o.end_reason(),
        }
    }
}

impl Iterator for Instances {
    type Item = Instance;
    fn next(&mut self) -> Option<Instance> {
        match &mut self.inner {
            InstancesInner::Base(b) => b.next().map(|o| Instance {
                start: o.clone(),
                recurrence_id: o,
            }),
            InstancesInner::Overrides(o) => o.next(),
        }
    }
}

/// A day at or before `z` that `cal` can represent, found by doubling the
/// distance back (at most 64 probes); `None` when there is none.
fn representable_at_or_before(cal: &dyn calendar::Calendar, z: i64) -> Option<i64> {
    let mut step: i64 = 0;
    loop {
        let d = z.checked_sub(step)?;
        if cal.date_from_days(d).is_ok() {
            return Some(d);
        }
        step = if step == 0 { 1 } else { step.checked_mul(2)? };
    }
}

/// The set's end reason from its rules' reasons (ADR-0052): a rule that
/// stopped at the supported range makes the whole set end there;
/// otherwise a single rule's reason is the set's, and several rules that
/// ended differently report `Exhausted`.
fn combine_reasons(reasons: &[EndReason]) -> EndReason {
    if reasons.contains(&EndReason::RangeEnd) {
        EndReason::RangeEnd
    } else if reasons.windows(2).all(|w| w[0] == w[1]) {
        reasons.first().copied().unwrap_or(EndReason::Exhausted)
    } else {
        EndReason::Exhausted
    }
}

/// Members walked before [`RecurrenceSet::end_reason`]
/// takes a shortcut. A Gregorian rule with three members runs to its COUNT,
/// UNTIL or the range end: its candidates repeat every 400-year cycle, so it
/// never ends by an empty span later (ADR-0010).
const END_PROBE: usize = 3;

/// One rule's end reason as its cursor would report it (ADR-0061).
fn rule_end_reason(p: Plan) -> EndReason {
    let mut probe = Cursor::new(p.clone());
    if probe.by_ref().take(END_PROBE).count() < END_PROBE {
        return probe.end_reason().unwrap_or(EndReason::Exhausted);
    }
    if let Some(r) = crate::access::nth_uniform(&p, u64::MAX) {
        return r.err().unwrap_or(EndReason::Exhausted);
    }
    if p.count.is_some() {
        // Residual cost: walked up to COUNT members (at most 2^32 - 1).
        probe.by_ref().for_each(drop);
        return probe.end_reason().unwrap_or(EndReason::Exhausted);
    }
    // No COUNT: the reason is decided at UNTIL or at the range end, so a
    // cursor started a period before the earlier of the two reaches it.
    let end = p
        .until_key
        .map_or(p.range_end_key(), |u| u.min(p.range_end_key()));
    let (civil, _) = p.civil_window(end, end);
    let k0 = Gen::new(p.clone())
        .last_index_at_or_before(civil)
        .saturating_sub(1);
    let mut tail = Cursor::starting_at(p, k0, false);
    tail.by_ref().for_each(drop);
    tail.end_reason().unwrap_or(EndReason::Exhausted)
}

/// Merges sorted streams (ascending), removes EXDATEs and duplicates. The
/// first `rules` streams are rule streams; the last holds the RDATEs.
pub struct SetIter {
    heap: BinaryHeap<Reverse<(i64, usize)>>,
    streams: Streams,
    heads: Vec<Option<Occurrence>>,
    rules: usize,
    ex: BTreeSet<i64>,
    last: Option<i64>,
    done: bool,
}

impl SetIter {
    fn new(rules: Streams, rdates: &[Stamp], exdates: &[Stamp]) -> Result<SetIter, Error> {
        let mut r: Vec<Occurrence> = rdates
            .iter()
            .map(Stamp::to_occurrence)
            .collect::<Result<_, _>>()?;
        r.sort_by_key(Occurrence::key);
        let ex = exdates
            .iter()
            .map(|e| e.to_occurrence().map(|o| o.key()))
            .collect::<Result<_, _>>()?;
        let n_rules = rules.len();
        let mut streams = rules;
        streams.push(Box::new(ListStream::new(r, EndReason::Exhausted)));
        let mut heap = BinaryHeap::new();
        let mut heads = Vec::with_capacity(streams.len());
        for (i, s) in streams.iter_mut().enumerate() {
            let h = s.next();
            if let Some(o) = &h {
                heap.push(Reverse((o.key(), i)));
            }
            heads.push(h);
        }
        Ok(SetIter {
            heap,
            streams,
            heads,
            rules: n_rules,
            ex,
            last: None,
            done: false,
        })
    }

    /// Why the set ended; `None` until the iterator has returned `None`.
    /// A rule that stopped at the supported range makes the whole set end
    /// there; otherwise a single rule's reason is the set's, and several
    /// rules that ended differently report `Exhausted` (ADR-0052).
    pub fn end_reason(&self) -> Option<EndReason> {
        if !self.done {
            return None;
        }
        let reasons: Vec<EndReason> = self.streams[..self.rules]
            .iter()
            .map(|s| s.end_reason().unwrap_or(EndReason::Exhausted))
            .collect();
        Some(combine_reasons(&reasons))
    }
}

impl Iterator for SetIter {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        while let Some(Reverse((k, i))) = self.heap.pop() {
            let next = self.streams[i].next();
            if let Some(n) = &next {
                self.heap.push(Reverse((n.key(), i)));
            }
            // INVARIANT: a stream is in the heap only while its head is set.
            let Some(o) = core::mem::replace(&mut self.heads[i], next) else {
                continue;
            };
            // §3.8.5.3: duplicates count once; EXDATE takes precedence.
            if self.last == Some(k) || self.ex.contains(&k) {
                continue;
            }
            self.last = Some(k);
            return Some(o);
        }
        self.done = true;
        None
    }
}

/// Merges descending streams, removes EXDATEs and duplicates. On equal
/// keys the lowest stream index wins, as in [`SetIter`], so a rule instance
/// and an RDATE at the same instant are reported in the same form forward
/// and in reverse (ADR-0013; found by the widened access tests).
struct MergeDesc {
    heap: BinaryHeap<(i64, Reverse<usize>)>,
    streams: Vec<Peekable<Box<dyn Iterator<Item = Occurrence>>>>,
    ex: BTreeSet<i64>,
    last: Option<i64>,
}

impl MergeDesc {
    fn new(streams: Vec<Box<dyn Iterator<Item = Occurrence>>>, ex: BTreeSet<i64>) -> MergeDesc {
        let mut streams: Vec<_> = streams.into_iter().map(|s| s.peekable()).collect();
        let mut heap = BinaryHeap::new();
        for (i, s) in streams.iter_mut().enumerate() {
            if let Some(o) = s.peek() {
                heap.push((o.key(), Reverse(i)));
            }
        }
        MergeDesc {
            heap,
            streams,
            ex,
            last: None,
        }
    }
}

impl Iterator for MergeDesc {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        while let Some((k, Reverse(i))) = self.heap.pop() {
            // INVARIANT: a stream is in the heap only after `peek` returned a
            // value, so `next` returns that value.
            let o = self.streams[i].next().expect("peeked");
            if let Some(n) = self.streams[i].peek() {
                self.heap.push((n.key(), Reverse(i)));
            }
            if self.last == Some(k) || self.ex.contains(&k) {
                continue;
            }
            self.last = Some(k);
            return Some(o);
        }
        None
    }
}

// ---- overrides (ADR-0037) ---------------------------------------------------

/// Civil-time shift applied by a RANGE=THISANDFUTURE override.
#[derive(Clone, Debug)]
struct Shift {
    from_key: i64,
    delta: i64,
}

/// Local civil time of a jiff instant, as Occur's civil type.
fn civil_of(d: jiff::civil::DateTime) -> i64 {
    // INVARIANT: every jiff civil datetime is a valid civil date and time
    // with second 0..=59, so both constructors succeed.
    DateTime::new(
        crate::civil::Date::new(
            i32::from(d.year()),
            d.month().unsigned_abs(),
            d.day().unsigned_abs(),
        )
        .expect("valid"),
        d.hour().unsigned_abs(),
        d.minute().unsigned_abs(),
        d.second().unsigned_abs(),
    )
    .expect("valid")
    .civil_seconds()
}

/// The DTSTART-zone local civil seconds of an occurrence, or `None` when a
/// UTC value lies past jiff's largest instant and so has no local time in
/// DTSTART's zone (ADR-0052, ADR-0056).
fn local_in(kind: &Kind, o: &Occurrence) -> Option<i64> {
    Some(match (kind, o) {
        (Kind::Zoned(tz), Occurrence::Zoned(z)) => {
            civil_of(z.with_time_zone(tz.clone()).datetime())
        }
        (Kind::Zoned(tz), Occurrence::Utc(u)) => {
            let ts = jiff::Timestamp::from_second(u.civil_seconds()).ok()?;
            civil_of(ts.to_zoned_datetime(tz.clone()).datetime())
        }
        (Kind::Utc, o) => o.key(),
        (_, o) => o.local().civil_seconds(),
    })
}

/// Shift an occurrence by `delta` civil seconds in DTSTART's zone and
/// resolve per §3.3.5. `None` when the shifted value lies past the end of
/// the supported range (ADR-0056).
fn shifted(kind: &Kind, o: &Occurrence, delta: i64) -> Option<Occurrence> {
    let c = local_in(kind, o)?.checked_add(delta)?;
    if c > crate::range::MAX_CIVIL.civil_seconds() {
        return None;
    }
    let l = DateTime::from_civil_seconds(c);
    Some(match kind {
        Kind::Date => Occurrence::Date(l.date),
        Kind::Floating => Occurrence::Floating(l),
        Kind::Utc => Occurrence::Utc(l),
        Kind::Zoned(tz) => Occurrence::Zoned(tz::resolve(l, tz).ok()?.zoned),
    })
}

struct OverrideIter {
    /// ADR-0063 (B5): keyed by (start, RECURRENCE-ID), so two instances
    /// that start at the same time are both kept, in RECURRENCE-ID order.
    pending: BTreeMap<(i64, i64), Instance>,
    base: SetIter,
    base_head: Option<Occurrence>,
    /// An instance was shifted past the supported range (ADR-0056).
    range_end: bool,
    done: bool,
    singles: BTreeMap<i64, Occurrence>,
    moved: Vec<Instance>,
    shifts: Vec<Shift>,
    kind: Kind,
    max_shift: i64,
}

impl OverrideIter {
    fn new(set: &RecurrenceSet) -> Result<OverrideIter, Error> {
        let kind = set.dtstart.kind();
        let mut singles = BTreeMap::new();
        let mut shifts = Vec::new();
        let mut moved = Vec::new();
        for o in &set.overrides {
            let rid = o.recurrence_id.to_occurrence()?;
            let new = o.start.to_occurrence()?;
            match o.range {
                Range::ThisInstance => {
                    singles.insert(rid.key(), new.clone());
                    moved.push(Instance {
                        start: new,
                        recurrence_id: rid,
                    });
                }
                Range::ThisAndFuture => {
                    // ADR-0056: an override whose values have no local time in
                    // DTSTART's zone is a typed error, found at construction.
                    let local = |o: &Occurrence| {
                        local_in(&kind, o).ok_or_else(|| {
                            Error::out_of_range(format!(
                                "override value {o} is past the last instant DTSTART's zone \
                                 can express"
                            ))
                        })
                    };
                    shifts.push(Shift {
                        from_key: rid.key(),
                        delta: local(&new)? - local(&rid)?,
                    })
                }
            }
        }
        shifts.sort_by_key(|s| s.from_key);
        moved.sort_by_key(|i| i.start.key());
        let max_shift = shifts.iter().map(|s| s.delta.abs()).max().unwrap_or(0) + 2 * 26 * 3600;
        let mut base = set.base_iter()?;
        let base_head = base.next();
        Ok(OverrideIter {
            pending: BTreeMap::new(),
            base,
            base_head,
            range_end: false,
            done: false,
            singles,
            moved,
            shifts,
            kind,
            max_shift,
        })
    }

    fn transform(&mut self, o: Occurrence) -> Option<Instance> {
        let k = o.key();
        if self.singles.contains_key(&k) {
            return None; // emitted from `moved`
        }
        // The latest THISANDFUTURE at or before this instance governs it
        // ("Subsequent instances defined in separate components are not
        // impacted", §3.8.4.4).
        let start = match self.shifts.iter().rev().find(|s| s.from_key <= k) {
            Some(s) => match shifted(&self.kind, &o, s.delta) {
                Some(v) => v,
                None => {
                    // ADR-0056: shifted past the supported range; the set
                    // ends there and reports it.
                    self.range_end = true;
                    return None;
                }
            },
            None => o.clone(),
        };
        Some(Instance {
            start,
            recurrence_id: o,
        })
    }

    fn end_reason(&self) -> Option<EndReason> {
        if !self.done {
            return None;
        }
        if self.range_end {
            return Some(EndReason::RangeEnd);
        }
        self.base.end_reason()
    }
}

impl Iterator for OverrideIter {
    type Item = Instance;
    fn next(&mut self) -> Option<Instance> {
        loop {
            // Transformed instances can move by at most `max_shift`, so a
            // pending instance is final once the base stream has passed its
            // key plus that bound; moved singles are final once the base has
            // passed them by the same bound.
            let horizon = self
                .base_head
                .as_ref()
                .map(|o| o.key().saturating_sub(self.max_shift));
            while let Some(m) = self.moved.first() {
                if horizon.is_none_or(|h| m.start.key() < h) {
                    let m = self.moved.remove(0);
                    self.pending
                        .insert((m.start.key(), m.recurrence_id.key()), m);
                } else {
                    break;
                }
            }
            if let Some((&(k, _), _)) = self.pending.first_key_value()
                && horizon.is_none_or(|h| k < h)
            {
                return self.pending.pop_first().map(|(_, v)| v);
            }
            if self.range_end {
                // ADR-0056: nothing after an instance shifted past the range
                // is produced; flush what is pending.
                self.base_head = None;
                if self.pending.is_empty() && self.moved.is_empty() {
                    self.done = true;
                    return None;
                }
                continue;
            }
            let next = self.base.next();
            match core::mem::replace(&mut self.base_head, next) {
                Some(o) => {
                    if let Some(inst) = self.transform(o) {
                        self.pending
                            .insert((inst.start.key(), inst.recurrence_id.key()), inst);
                    }
                }
                None => {
                    if self.pending.is_empty() && self.moved.is_empty() {
                        self.done = true;
                        return None;
                    }
                }
            }
        }
    }
}
