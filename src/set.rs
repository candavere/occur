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
use crate::compat::{Compat, DtstartPolicy, ExrulePolicy};
use crate::cursor::{Cursor, Gen, RevCursor};
use crate::error::Error;
use crate::oracle;
use crate::plan::{GapPolicy, Plan};
use crate::range::{self, EndReason};
use crate::raw::RawOccurrence;
use crate::rule::Rule;
use crate::steps::{Meter, MeterPool};
use crate::tz::{self, Zones};
use crate::value::{self, Kind, Occurrence, Stamp};
use crate::vtimezone::VTimeZone;
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

/// A stream of rule occurrences that can say why it ended (ADR-0052).
/// `Send + Sync + Debug`, so the public iterators built on it are too.
trait RuleStream: Iterator<Item = Occurrence> + Send + Sync + core::fmt::Debug {
    /// `Some` once the stream has returned `None`.
    fn end_reason(&self) -> Option<EndReason>;
    fn detach_budget(&mut self, idle: &Meter);
}

impl RuleStream for Cursor {
    fn end_reason(&self) -> Option<EndReason> {
        Cursor::end_reason(self)
    }

    fn detach_budget(&mut self, idle: &Meter) {
        Cursor::detach_budget(self, idle);
    }
}

impl RuleStream for oracle::OracleStream {
    fn end_reason(&self) -> Option<EndReason> {
        oracle::OracleStream::end_reason(self)
    }

    fn detach_budget(&mut self, idle: &Meter) {
        oracle::OracleStream::detach_budget(self, idle);
    }
}

/// A finished list of occurrences with the reason it ends.
#[derive(Debug)]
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

    fn detach_budget(&mut self, _idle: &Meter) {}
}

type Streams = Vec<Box<dyn RuleStream>>;

/// The `n`th member of a set, or why the set ends before it (ADR-0052).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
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
/// Verification scaffolding, reached as `occur::__internal::Strategy`; not
/// part of the stable API.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Strategy {
    /// Lazy next-occurrence cursor (unbounded; the default).
    Cursor,
    /// Generate-and-filter over every period up to a horizon (bounded).
    Oracle,
}

/// The default number of instances one collecting call of `occur-cli` or a
/// language binding returns (end state, build step 3b; SECURITY.md).
///
/// The library's own collecting calls ([`RecurrenceSet::between`] and its
/// variants) are bounded by the step budget alone. A front end that turns a
/// window into a list for its caller (a Python list, a JS array, a C
/// buffer) collects at most this many unless the caller passes another
/// limit, through [`RecurrenceSet::between_limited`] and its variants, which
/// stop the walk at the limit, and tells the caller when the list was cut.
/// `occur-cli` keeps its own smaller default, `--limit 20`.
pub const DEFAULT_COLLECTION_LIMIT: usize = 100_000;

/// How more than one RRULE is treated (ADR-0038). RFC 5545 §3.8.5.3:
/// "The recurrence set generated with multiple "RRULE" properties is
/// undefined."
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MultipleRrules {
    /// Reject the input (the default).
    #[default]
    Reject,
    /// Opt-in: the set is the union of every rule's instances, each rule
    /// applying its own COUNT / UNTIL. This is Occur's choice, not RFC 5545.
    Union,
}

/// What [`RecurrenceSet::parse_with`] does with a content line that is
/// not DTSTART, RRULE, RDATE, EXDATE or a VTIMEZONE block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UnknownProperties {
    /// Reject the input (the default, ADR-0029).
    #[default]
    Reject,
    /// Skip the line. For callers that pass a whole component's lines
    /// (SUMMARY, UID, `BEGIN:VEVENT`, ...) and want only the recurrence
    /// set. Malformed DTSTART, RRULE, RDATE, EXDATE and VTIMEZONE lines are
    /// still errors, EXRULE is never skipped (it would change the set: it
    /// is rejected, or subtracted under
    /// [`ExrulePolicy::Exclude`](crate::options::ExrulePolicy::Exclude)),
    /// and an unknown property inside a VTIMEZONE block is still rejected.
    Ignore,
}

/// Parse and expansion options. Built from `Options::default()` with the
/// `with_*` methods; the fields are private, with a getter each.
#[derive(Clone)]
#[non_exhaustive]
pub struct Options {
    /// Calendar systems for RSCALE (ADR-0030). Default: Gregorian only.
    calendars: Arc<dyn CalendarProvider>,
    /// The compatibility policies, the DST-gap policy and the
    /// multiple-RRULE policy among them (end state, build step 4), so
    /// `with_gap`, `with_multiple_rrules` and `with_compat` all change one
    /// value and the last call wins.
    compat: Compat,
    /// See [`Options::step_budget`].
    step_budget: u64,
    /// See [`Options::tzdb`].
    tzdb: Option<jiff::tz::TimeZoneDatabase>,
    unknown_properties: UnknownProperties,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            calendars: Arc::new(BuiltinCalendars::new()),
            compat: Compat::strict(),
            step_budget: crate::steps::DEFAULT_STEP_BUDGET,
            tzdb: None,
            unknown_properties: UnknownProperties::default(),
        }
    }
}

impl Options {
    /// The defaults with RSCALE calendars from `calendars`.
    pub fn with_calendars(mut self, calendars: Arc<dyn CalendarProvider>) -> Options {
        self.calendars = calendars;
        self
    }
    /// The DST-gap policy (ADR-0005). Sets that field of
    /// [`compat`](Options::compat) and nothing else.
    pub fn with_gap(mut self, gap: GapPolicy) -> Options {
        self.compat = self.compat.with_gap(gap);
        self
    }
    /// How more than one RRULE is treated (ADR-0038). Sets that field of
    /// [`compat`](Options::compat) and nothing else.
    pub fn with_multiple_rrules(mut self, m: MultipleRrules) -> Options {
        self.compat = self.compat.with_multiple_rrules(m);
        self
    }
    /// Every compatibility policy at once (end state, build step 4),
    /// replacing the gap and multiple-RRULE policies set before; a later
    /// [`with_gap`](Options::with_gap) or
    /// [`with_multiple_rrules`](Options::with_multiple_rrules) changes only
    /// its own field. Default [`Compat::strict`].
    pub fn with_compat(mut self, compat: Compat) -> Options {
        self.compat = compat;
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
    /// What parsing does with an unknown property line (default
    /// [`UnknownProperties::Reject`]).
    pub fn with_unknown_properties(mut self, u: UnknownProperties) -> Options {
        self.unknown_properties = u;
        self
    }

    /// Calendar systems for RSCALE (ADR-0030).
    pub fn calendars(&self) -> &Arc<dyn CalendarProvider> {
        &self.calendars
    }
    /// The DST-gap policy (ADR-0005).
    pub fn gap(&self) -> GapPolicy {
        self.compat.gap()
    }
    /// How more than one RRULE is treated (ADR-0038).
    pub fn multiple_rrules(&self) -> MultipleRrules {
        self.compat.multiple_rrules()
    }
    /// The compatibility policies (default [`Compat::strict`]).
    pub fn compat(&self) -> Compat {
        self.compat
    }
    /// The most periods one call may visit before it returns
    /// [`Error::StepBudgetExceeded`] (ADR-0063). Applies to every call that
    /// is not a lazy iterator: `nth`, `nth_or_end`, `nth_instance`,
    /// `end_reason`, `between`, `between_instances`, `between_keys`,
    /// `contains`, and the collecting forms of `iter_rev`, `iter_rev_from`
    /// and `instances_rev`. Default
    /// [`DEFAULT_STEP_BUDGET`](crate::options::DEFAULT_STEP_BUDGET).
    pub fn step_budget(&self) -> u64 {
        self.step_budget
    }
    /// The IANA time-zone database TZIDs are read from. `None` (the
    /// default) is jiff's bundled copy (ADR-0002), whose version
    /// [`tzdb_version`](crate::tz::tzdb_version) reports; a database supplied
    /// with [`with_tzdb`](Options::with_tzdb) is the caller's to version.
    pub fn tzdb(&self) -> Option<&jiff::tz::TimeZoneDatabase> {
        self.tzdb.as_ref()
    }
    /// What parsing does with an unknown property line.
    pub fn unknown_properties(&self) -> UnknownProperties {
        self.unknown_properties
    }
}

impl core::fmt::Debug for Options {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Options")
            .field("compat", &self.compat)
            .field("step_budget", &self.step_budget)
            .field("tzdb", &self.tzdb.is_some())
            .field("unknown_properties", &self.unknown_properties)
            .finish_non_exhaustive()
    }
}

/// The effective range of a RECURRENCE-ID (RFC 5545 §3.2.13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Range {
    /// The single instance (the default range).
    ThisInstance,
    /// `RANGE=THISANDFUTURE`: the instance and all subsequent instances.
    ThisAndFuture,
}

/// A rescheduled or cancelled instance: an overriding component's
/// RECURRENCE-ID and its new DTSTART, or no start for a cancelled instance
/// (ADR-0037). Build it with [`Override::new`] or [`Override::cancelled`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Override {
    recurrence_id: Stamp,
    /// `None` for a cancelled instance.
    start: Option<Stamp>,
    range: Range,
}

impl Override {
    /// An override that moves the instance identified by `recurrence_id`
    /// to `start`, for that instance alone or, with
    /// [`Range::ThisAndFuture`], for it and every later instance.
    pub fn new(recurrence_id: Stamp, start: Stamp, range: Range) -> Override {
        Override {
            recurrence_id,
            start: Some(start),
            range,
        }
    }

    /// An override that removes the instance identified by
    /// `recurrence_id` (an overriding component with `STATUS:CANCELLED`,
    /// RFC 5545 §3.8.1.11). Only that instance is removed
    /// ([`Range::ThisInstance`]); unlike an EXDATE, the RECURRENCE-ID must
    /// identify an instance of the set.
    pub fn cancelled(recurrence_id: Stamp) -> Override {
        Override {
            recurrence_id,
            start: None,
            range: Range::ThisInstance,
        }
    }

    /// The RECURRENCE-ID: the original start of the instance it overrides.
    pub fn recurrence_id(&self) -> &Stamp {
        &self.recurrence_id
    }

    /// The new start; `None` for a cancelled instance.
    pub fn start(&self) -> Option<&Stamp> {
        self.start.as_ref()
    }

    /// The RECURRENCE-ID's range.
    pub fn range(&self) -> Range {
        self.range
    }

    /// True for an override built with [`Override::cancelled`].
    pub fn is_cancelled(&self) -> bool {
        self.start.is_none()
    }
}

/// One member of the expanded set with the RECURRENCE-ID that identifies
/// it (equal to the start unless an override moved it).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Instance {
    start: Occurrence,
    recurrence_id: Occurrence,
}

impl Instance {
    /// When this instance starts (after any override).
    pub fn start(&self) -> &Occurrence {
        &self.start
    }

    /// The RECURRENCE-ID that identifies it: its start before any override.
    pub fn recurrence_id(&self) -> &Occurrence {
        &self.recurrence_id
    }

    /// True when an override moved this instance (its start differs from
    /// its RECURRENCE-ID).
    pub fn is_moved(&self) -> bool {
        self.start != self.recurrence_id
    }

    /// The start and the RECURRENCE-ID, by value.
    pub fn into_parts(self) -> (Occurrence, Occurrence) {
        (self.start, self.recurrence_id)
    }

    /// An instance no override moved: its RECURRENCE-ID is its start.
    pub(crate) fn unmoved(o: Occurrence) -> Instance {
        Instance {
            start: o.clone(),
            recurrence_id: o,
        }
    }
}

/// DTSTART plus RRULE(s), RDATE, EXDATE and overrides.
#[derive(Clone)]
pub struct RecurrenceSet {
    dtstart: Stamp,
    // End state, build step 3c: shared, so the copy a metered call makes
    // (`metered`) does not allocate.
    rrules: Arc<Vec<Rule>>,
    rdates: Arc<Vec<Stamp>>,
    exdates: Arc<Vec<Stamp>>,
    /// EXRULEs, under `ExrulePolicy::Exclude` only (end state, build step
    /// 4).
    exrules: Arc<Vec<Rule>>,
    overrides: Arc<Vec<Override>>,
    options: Options,
    /// The step budget of the active metered call, if one is in progress
    /// (ADR-0063). `None` on every value a caller holds.
    meter: Option<Meter>,
    /// One plan per RRULE, built when the set is built or changed (end
    /// state, build step 3c). Empty when building
    /// them failed; [`plans`](Self::plans) then builds them again and
    /// reports the error.
    plans: Arc<Vec<Plan>>,
    /// One plan per EXRULE, built with the RRULE plans.
    explans: Arc<Vec<Plan>>,
    /// The reusable step counter of metered calls (end state, build step
    /// 3c).
    pool: MeterPool,
    /// Pre-allocated meter handle used when detaching a lazy iterator from
    /// `pool` without allocating.
    idle_meter: Meter,
}

impl core::fmt::Debug for RecurrenceSet {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RecurrenceSet")
            .field("dtstart", &self.dtstart)
            .field("rrules", &self.rrules)
            .field("rdates", &self.rdates)
            .field("exdates", &self.exdates)
            .field("exrules", &self.exrules)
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
            rrules: Arc::new(vec![]),
            rdates: Arc::new(vec![]),
            exdates: Arc::new(vec![]),
            exrules: Arc::new(vec![]),
            overrides: Arc::new(vec![]),
            options: Options::default(),
            meter: None,
            plans: Arc::new(vec![]),
            explans: Arc::new(vec![]),
            pool: MeterPool::new(),
            idle_meter: Meter::with_budget(crate::steps::DEFAULT_STEP_BUDGET),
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
                if zones
                    .lookup_iana(vtz.tzid().trim_start_matches('/'))
                    .is_err()
                {
                    zones.insert(vtz.tzid(), vtz.compile_within(options.step_budget)?);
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
        let mut exrules = vec![];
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
                    // ADR-0029 (amended): the value follows the first ':'
                    // outside a quoted parameter value (RFC 5545 §3.1).
                    let cl = value::ContentLine::parse(l)?;
                    rrules.push(Rule::parse_compat(&cl.value, &options.compat)?);
                }
                "RDATE" => rdates.extend(value::parse_date_list_in(l, "RDATE", &zones)?),
                "EXDATE" => exdates.extend(value::parse_date_list_in(l, "EXDATE", &zones)?),
                // End state, build step 4: ExrulePolicy::Exclude.
                "EXRULE" if options.compat.exrule() == ExrulePolicy::Exclude => {
                    let cl = value::ContentLine::parse(l)?;
                    exrules.push(Rule::parse_compat(&cl.value, &options.compat)?);
                }
                // EXRULE changes the set, so it is never skipped (ADR-0029).
                other
                    if other != "EXRULE"
                        && options.unknown_properties == UnknownProperties::Ignore => {}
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
            rrules: Arc::new(rrules),
            rdates: Arc::new(rdates),
            exdates: Arc::new(exdates),
            exrules: Arc::new(exrules),
            overrides: Arc::new(vec![]),
            options: options.clone(),
            meter: None,
            plans: Arc::new(vec![]),
            explans: Arc::new(vec![]),
            pool: MeterPool::new(),
            idle_meter: Meter::with_budget(crate::steps::DEFAULT_STEP_BUDGET),
        };
        set.checked()
    }

    /// A set from its parts, for callers that parse iCalendar themselves
    /// (with `ical`, `icalendar`, `calcard`, ...) and hold the values
    /// already. Runs the same checks as parsing and the `with_*` methods:
    /// value types against DTSTART (ADR-0013), more than one RRULE only
    /// with [`MultipleRrules::Union`] (ADR-0038), RSCALE resolution, and
    /// each override as [`with_override`](Self::with_override) checks it,
    /// in order.
    pub fn from_parts(
        dtstart: Stamp,
        rrules: Vec<Rule>,
        rdates: Vec<Stamp>,
        exdates: Vec<Stamp>,
        overrides: Vec<Override>,
        options: Options,
    ) -> Result<RecurrenceSet, Error> {
        let set = RecurrenceSet {
            dtstart,
            rrules: Arc::new(rrules),
            rdates: Arc::new(rdates),
            exdates: Arc::new(exdates),
            exrules: Arc::new(vec![]),
            overrides: Arc::new(vec![]),
            options,
            meter: None,
            plans: Arc::new(vec![]),
            explans: Arc::new(vec![]),
            pool: MeterPool::new(),
            idle_meter: Meter::with_budget(crate::steps::DEFAULT_STEP_BUDGET),
        };
        let set = set.checked()?;
        overrides
            .into_iter()
            .try_fold(set, |set, o| set.with_override(o))
    }

    /// The set as iCalendar content lines: DTSTART, each RRULE (in
    /// [`Rule`]'s canonical form), then one RDATE and one EXDATE line per
    /// value. [`parse_with`](Self::parse_with) with the same options reads
    /// them back to an equal set. Overrides are not included (each is its
    /// own component with a RECURRENCE-ID, which Occur does not write,
    /// ADR-0001), and a zone compiled from a VTIMEZONE is named by its TZID
    /// without the VTIMEZONE block. A zoned value whose zone has no name is
    /// an [`Error::Unsupported`].
    pub fn to_ics_lines(&self) -> Result<Vec<String>, Error> {
        let mut out = Vec::new();
        out.push(value::content_line("DTSTART", &self.dtstart)?);
        for r in self.rrules.iter() {
            out.push(format!("RRULE:{r}"));
        }
        for v in self.rdates.iter() {
            out.push(value::content_line("RDATE", v)?);
        }
        for v in self.exdates.iter() {
            out.push(value::content_line("EXDATE", v)?);
        }
        for r in self.exrules.iter() {
            out.push(format!("EXRULE:{r}"));
        }
        Ok(out)
    }

    /// The overrides, in the order they were added.
    pub fn overrides(&self) -> &[Override] {
        &self.overrides
    }
    /// The RDATE values.
    pub fn rdates(&self) -> &[Stamp] {
        &self.rdates
    }
    /// The EXDATE values.
    pub fn exdates(&self) -> &[Stamp] {
        &self.exdates
    }
    /// The EXRULEs (end state, build step 4); empty unless the options
    /// have [`ExrulePolicy::Exclude`](crate::options::ExrulePolicy::Exclude).
    pub fn exrules(&self) -> &[Rule] {
        &self.exrules
    }
    /// Add an EXRULE (end state, build step 4). An error unless the set's
    /// options have [`ExrulePolicy::Exclude`](crate::options::ExrulePolicy::Exclude),
    /// since RFC 5545 removed EXRULE.
    pub fn with_exrule(mut self, rule: Rule) -> Result<Self, Error> {
        Arc::make_mut(&mut self.exrules).push(rule);
        self.checked()
    }

    pub fn with_options(mut self, options: Options) -> Result<Self, Error> {
        self.options = options;
        self.checked()
    }
    pub fn with_rrule(mut self, rule: Rule) -> Result<Self, Error> {
        Arc::make_mut(&mut self.rrules).push(rule);
        self.checked()
    }
    pub fn with_rdate(mut self, s: Stamp) -> Result<Self, Error> {
        Arc::make_mut(&mut self.rdates).push(s);
        self.checked()
    }
    pub fn with_exdate(mut self, s: Stamp) -> Result<Self, Error> {
        Arc::make_mut(&mut self.exdates).push(s);
        self.checked()
    }
    /// Change the DST-gap policy (ADR-0005).
    pub fn with_gap_policy(mut self, gap: GapPolicy) -> Self {
        self.options.compat = self.options.compat.with_gap(gap);
        // The plans carry the policy. Building them cannot fail here for a
        // set that was checked; if it does, `plans` reports it later.
        self.plans = Arc::new(self.build_plans().unwrap_or_default());
        self.explans = Arc::new(self.build_explans().unwrap_or_default());
        self
    }

    /// Add a RECURRENCE-ID override (ADR-0037). The RECURRENCE-ID must
    /// have DTSTART's value type (§3.8.4.4 "MUST have the same value type")
    /// and must identify an instance of the set as it stands without
    /// overrides; otherwise this is an error.
    pub fn with_override(mut self, o: Override) -> Result<Self, Error> {
        let k = self.dtstart.kind();
        if !k.compatible(&o.recurrence_id.kind())
            || o.start.as_ref().is_some_and(|s| !k.compatible(&s.kind()))
        {
            return Err(Error::value(
                "RECURRENCE-ID and the override's DTSTART MUST have the value type of DTSTART (§3.8.4.4)",
            ));
        }
        if let Some(start) = &o.start
            && matches!(k, Kind::Date) != matches!(start, Stamp::Date(_))
        {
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
        let overrides = Arc::make_mut(&mut self.overrides);
        overrides.retain(|x| x.recurrence_id.to_occurrence().map(|r| r.key()) != Ok(rid));
        overrides.push(o);
        Ok(self)
    }

    /// The options this set was parsed or built with.
    pub fn options(&self) -> &Options {
        &self.options
    }
    pub fn gap_policy(&self) -> GapPolicy {
        self.options.compat.gap()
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
    fn checked(mut self) -> Result<Self, Error> {
        let k = self.dtstart.kind();
        for (what, list) in [("RDATE", &self.rdates), ("EXDATE", &self.exdates)] {
            for v in list.iter() {
                if !k.compatible(&v.kind()) {
                    return Err(Error::value(format!(
                        "{what} value {v:?} does not match the value type of DTSTART"
                    )));
                }
            }
        }
        if self.rrules.len() > 1 && self.options.compat.multiple_rrules() == MultipleRrules::Reject
        {
            // ADR-0038, §3.8.5.3: "The recurrence set generated with multiple
            // "RRULE" properties is undefined."
            return Err(Error::rule(
                "more than one RRULE is undefined (§3.8.5.3); opt in with MultipleRrules::Union",
            ));
        }
        if !self.exrules.is_empty() && self.options.compat.exrule() != ExrulePolicy::Exclude {
            return Err(Error::value(
                "EXRULE was removed in RFC 5545; opt in with ExrulePolicy::Exclude",
            ));
        }
        // End state, build step 3c: the plans are built once here.
        self.plans = Arc::new(self.build_plans()?);
        self.explans = Arc::new(self.build_explans()?);
        Ok(self)
    }

    /// One plan per RRULE, carrying this value's meter: copies of the
    /// cached plans (no allocation beyond the Vec), or built afresh when
    /// the cache is empty.
    fn plans(&self) -> Result<Vec<Plan>, Error> {
        if self.plans.len() != self.rrules.len() {
            return self.build_plans();
        }
        Ok(self.plans.iter().map(|p| self.with_meter(p)).collect())
    }

    fn with_meter(&self, p: &Plan) -> Plan {
        let mut p = p.clone();
        if let Some(m) = &self.meter {
            p.meter = m.clone();
        }
        p
    }

    /// The one plan of a set that is a single RRULE with no RDATE, EXDATE
    /// or override: the sets the unboxed single-stream iterator and the
    /// raw access serve (end state, build step 3c). No allocation.
    fn direct_plan(&self) -> Option<Plan> {
        if self.rrules.len() != 1
            || self.plans.len() != 1
            || !self.rdates.is_empty()
            || !self.exdates.is_empty()
            || !self.exrules.is_empty()
            || !self.overrides.is_empty()
        {
            return None;
        }
        self.plans.first().map(|p| self.with_meter(p))
    }

    fn build_plans(&self) -> Result<Vec<Plan>, Error> {
        self.rrules
            .iter()
            .map(|r| {
                let cal = match &r.rscale {
                    None => Arc::new(calendar::Gregorian) as Arc<dyn calendar::Calendar>,
                    Some(name) => calendar::resolve(name, self.options.calendars.as_ref())?,
                };
                let mut p = Plan::with_compat(r, &self.dtstart, &self.options.compat, cal)?;
                if let Some(m) = &self.meter {
                    p.meter = m.clone();
                }
                Ok(p)
            })
            .collect()
    }

    /// One plan per EXRULE (end state, build step 4): the set's policies,
    /// except that DTSTART is an instance only when the EXRULE produces it
    /// (RFC 8984 §4.3.4).
    fn build_explans(&self) -> Result<Vec<Plan>, Error> {
        let compat = self
            .options
            .compat
            .with_dtstart(DtstartPolicy::OnlyIfMatching);
        self.exrules
            .iter()
            .map(|r| {
                let cal = match &r.rscale {
                    None => Arc::new(calendar::Gregorian) as Arc<dyn calendar::Calendar>,
                    Some(name) => calendar::resolve(name, self.options.calendars.as_ref())?,
                };
                let mut p = Plan::with_compat(r, &self.dtstart, &compat, cal)?;
                if let Some(m) = &self.meter {
                    p.meter = m.clone();
                }
                Ok(p)
            })
            .collect()
    }

    /// The EXRULE plans with this value's meter.
    fn explans(&self) -> Result<Vec<Plan>, Error> {
        if self.explans.len() != self.exrules.len() {
            return self.build_explans();
        }
        Ok(self.explans.iter().map(|p| self.with_meter(p)).collect())
    }

    /// Ascending EXRULE streams, starting near `lo` when given.
    fn ex_streams(&self, lo: Option<i64>) -> Result<Vec<Cursor>, Error> {
        Ok(self
            .explans()?
            .into_iter()
            .map(|p| match lo {
                Some(lo) => cursor_from(p, lo),
                None => Cursor::new(p),
            })
            .collect())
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
                    (Strategy::Oracle, Some(h)) => Box::new(oracle::OracleStream::new(p, h)),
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
            .map(|p| -> Box<dyn RuleStream> { Box::new(cursor_from(p, lo_key)) })
            .collect())
    }

    /// The base set from rule streams: plus RDATE, minus EXDATE and the
    /// EXRULEs (whose streams start near `lo` when given).
    fn merge_base(&self, streams: Streams, lo: Option<i64>) -> Result<SetIter, Error> {
        let mut it = SetIter::new(streams, &self.rdates, &self.exdates)?;
        if !self.exrules.is_empty() {
            it.exrules = self
                .ex_streams(lo)?
                .into_iter()
                .map(|mut c| {
                    let head = c.next().map(|o| o.key());
                    (c, head)
                })
                .collect();
        }
        Ok(it)
    }

    fn base_iter(&self) -> Result<SetIter, Error> {
        self.merge_base(self.rule_streams(Strategy::Cursor, None)?, None)
    }

    /// Base instances with key in `[lo, hi)`.
    /// The first `cap` base occurrences with key in `[lo, hi)`; the walk
    /// stops once `cap` are collected.
    fn base_between(&self, lo: i64, hi: i64, cap: usize) -> Result<Vec<Occurrence>, Error> {
        if let Some(p) = self.direct_plan() {
            // End state, build step 3c: one RRULE and nothing else is the
            // cursor itself, with no merge.
            let mut out = Vec::new();
            if hi > lo {
                let it = cursor_from(p, lo)
                    .skip_while(|o| o.key() < lo)
                    .take_while(|o| o.key() < hi)
                    .take(cap);
                out.extend(it);
            }
            return Ok(out);
        }
        let streams = self.rule_streams_from(lo)?;
        Ok(self
            .merge_base(streams, Some(lo))?
            .skip_while(|o| o.key() < lo)
            .take_while(|o| o.key() < hi)
            .take(cap)
            .collect())
    }

    fn base_contains(&self, key: i64) -> Result<bool, Error> {
        Ok(self
            .base_between(key, key.saturating_add(1), usize::MAX)?
            .iter()
            .any(|o| o.key() == key))
    }

    // ---- public iteration ----------------------------------------------

    /// The RRULE part alone (DTSTART included; RDATE and EXDATE not
    /// applied), from the cursor strategy. With several RRULEs (opt-in),
    /// their union.
    pub fn rule_occurrences(&self) -> Result<SetIter, Error> {
        if self.meter.is_some() {
            return SetIter::new(self.rule_streams(Strategy::Cursor, None)?, &[], &[]);
        }
        let m = self.metered();
        let r = SetIter::new(m.rule_streams(Strategy::Cursor, None)?, &[], &[]);
        let mut it = m.within_budget(r)?;
        it.detach_budget(&self.idle_meter);
        Ok(it)
    }

    /// Key below which a horizon-bounded oracle expansion is complete.
    ///
    /// The oracle visits the periods that start at or before `horizon`.
    /// With RFC 7529 SKIP=BACKWARD a period can produce a day up to one day
    /// before its own start (the last day of the previous month), so a
    /// period starting just after `horizon` can still add an instance
    /// before it; the bound is then one day earlier. Found by a property
    /// test seed (`RSCALE=CHINESE;FREQ=MONTHLY;BYMONTHDAY=-30;SKIP=BACKWARD`).
    #[doc(hidden)]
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
        let build = |s: &RecurrenceSet| -> Result<Instances, Error> {
            Ok(Instances {
                inner: if let Some(p) = s.direct_plan() {
                    // End state, build step 3c: one RRULE and nothing else is the
                    // cursor itself, with no merge.
                    InstancesInner::Direct(Cursor::new(p))
                } else if s.overrides.is_empty() {
                    InstancesInner::Base(s.base_iter()?)
                } else {
                    InstancesInner::Overrides(Box::new(OverrideIter::new(s)?))
                },
            })
        };
        if self.meter.is_some() {
            return build(self);
        }
        let m = self.metered();
        let r = build(&m);
        let mut it = m.within_budget(r)?;
        it.detach_budget(&self.idle_meter);
        Ok(it)
    }

    /// The full recurrence set from the chosen strategy, limited to `limit`
    /// instances. The oracle is bounded: only occurrences with key below
    /// [`complete_below`](Self::complete_below)`(horizon)` are returned.
    /// Overrides are not applied here; this is the strategy-comparison
    /// entry point.
    #[doc(hidden)]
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
            .and_then(|s| m.merge_base(s, None))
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
        self.between_keys_limited(lo, hi, usize::MAX)
    }

    /// The first `limit` instances of [`between`](Self::between): the walk
    /// stops once `limit` are collected, so memory follows `limit`, not the
    /// window (end state, build step 3b). Ask for `limit + 1` to learn
    /// whether the window holds more than `limit`. The CLI and the bindings
    /// use [`DEFAULT_COLLECTION_LIMIT`](crate::options::DEFAULT_COLLECTION_LIMIT)
    /// unless the caller asks for another limit.
    pub fn between_limited(
        &self,
        start: &Stamp,
        end: &Stamp,
        limit: usize,
    ) -> Result<Vec<Occurrence>, Error> {
        let (lo, hi) = (self.key_of(start)?, self.key_of(end)?);
        self.between_keys_limited(lo, hi, limit)
    }

    /// [`between_limited`](Self::between_limited) on [`Occurrence::key`]
    /// values, as [`between_keys`](Self::between_keys).
    pub fn between_keys_limited(
        &self,
        lo: i64,
        hi: i64,
        limit: usize,
    ) -> Result<Vec<Occurrence>, Error> {
        let m = self.metered();
        let r = m.between_keys_inner(lo, hi, limit);
        m.within_budget(r)
    }

    fn between_keys_inner(&self, lo: i64, hi: i64, cap: usize) -> Result<Vec<Occurrence>, Error> {
        if self.overrides.is_empty() {
            if hi <= lo {
                return Ok(vec![]);
            }
            return self.base_between(lo, hi, cap);
        }
        Ok(self
            .between_instances_inner(lo, hi, cap)?
            .into_iter()
            .map(|i| i.start)
            .collect())
    }

    /// Instances (with their RECURRENCE-IDs) whose start key lies in
    /// `[lo, hi)`, the first `cap` of them.
    fn between_instances_inner(
        &self,
        lo: i64,
        hi: i64,
        cap: usize,
    ) -> Result<Vec<Instance>, Error> {
        if hi <= lo || cap == 0 {
            return Ok(vec![]);
        }
        if self.overrides.is_empty() {
            return Ok(self
                .base_between(lo, hi, cap)?
                .into_iter()
                .map(Instance::unmoved)
                .collect());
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
            let mut v: Vec<(i64, i64, Instance)> = Vec::new();
            for o in self.overrides.iter() {
                let rid = o.recurrence_id.to_occurrence()?;
                let rk = rid.key();
                rids.insert(rk);
                // A cancelled instance only removes its base instance.
                let Some(start) = &o.start else { continue };
                let start = start.to_occurrence()?;
                let k = start.key();
                if (lo..hi).contains(&k) {
                    v.push((
                        k,
                        rk,
                        Instance {
                            start,
                            recurrence_id: rid,
                        },
                    ));
                }
            }
            // The first `cap` of the merged list come from at most `cap`
            // base instances that are kept plus the ones the overrides
            // remove, and base keys increase, so this many is enough.
            let base_cap = cap.saturating_add(rids.len());
            for o in self.base_between(lo, hi, base_cap)? {
                let k = o.key();
                if !rids.contains(&k) {
                    v.push((k, k, Instance::unmoved(o)));
                }
            }
            v.sort_by_key(|(k, rid, _)| (*k, *rid));
            v.truncate(cap);
            return Ok(v.into_iter().map(|(_, _, i)| i).collect());
        }
        // THISANDFUTURE shifts every later instance by at most `max_shift`
        // (end state, build step 3c): the base walk starts near
        // `lo - max_shift` instead of at DTSTART, within the step budget.
        Ok(OverrideIter::from_key(self, Some(lo))?
            .skip_while(|i| i.start.key() < lo)
            .take_while(|i| i.start.key() < hi)
            .take(cap)
            .collect())
    }

    /// [`between`](Self::between) with each instance's RECURRENCE-ID
    /// (ADR-0037): instances whose start lies in `[start, end)`, in order,
    /// within the step budget.
    pub fn between_instances(&self, start: &Stamp, end: &Stamp) -> Result<Vec<Instance>, Error> {
        self.between_instances_limited(start, end, usize::MAX)
    }

    /// The first `limit` instances of
    /// [`between_instances`](Self::between_instances), as
    /// [`between_limited`](Self::between_limited).
    pub fn between_instances_limited(
        &self,
        start: &Stamp,
        end: &Stamp,
        limit: usize,
    ) -> Result<Vec<Instance>, Error> {
        let (lo, hi) = (self.key_of(start)?, self.key_of(end)?);
        let m = self.metered();
        let r = m.between_instances_inner(lo, hi, limit);
        m.within_budget(r)
    }

    /// [`nth`](Self::nth) with the instance's RECURRENCE-ID (ADR-0037).
    /// Without overrides it is `nth` (closed form where there is one); with
    /// overrides it walks the instances within the step budget, after the
    /// same bounds `nth_or_end` checks first.
    pub fn nth_instance(&self, n: u64) -> Result<Option<Instance>, Error> {
        if self.overrides.is_empty() {
            return Ok(self.nth(n)?.map(Instance::unmoved));
        }
        let m = self.metered();
        let r = m.nth_instance_walk(n);
        m.within_budget(r)
    }

    fn nth_instance_walk(&self, n: u64) -> Result<Option<Instance>, Error> {
        if self.count_bound().is_some_and(|b| n >= b) || n >= self.max_members()? {
            return Ok(None);
        }
        let mut it = self.instances()?;
        let mut i: u64 = 0;
        // ADR-0063 (B7): counted in u64, never narrowed to usize.
        loop {
            match it.next() {
                Some(x) if i == n => return Ok(Some(x)),
                Some(_) => i += 1,
                None => return Ok(None),
            }
        }
    }

    /// [`iter_rev`](Self::iter_rev) with each instance's RECURRENCE-ID
    /// (ADR-0037). Needs a bounded set, as `iter_rev` does.
    pub fn instances_rev(&self) -> Result<InstancesRev, Error> {
        if !self.bounded() {
            return Err(Error::Unbounded);
        }
        if self.overrides.is_empty() {
            return Ok(InstancesRev {
                inner: InstancesRevInner::Plain(self.iter_rev()?),
            });
        }
        // ADR-0063: collected forward within the step budget.
        let m = self.metered();
        let r = m.instances().map(|it| it.collect::<Vec<Instance>>());
        let mut v = m.within_budget(r)?;
        v.reverse();
        Ok(InstancesRev {
            inner: InstancesRevInner::Collected(v.into_iter()),
        })
    }

    /// A copy whose walks count against a fresh step budget, unless this
    /// value already belongs to a budgeted call (ADR-0063).
    fn metered(&self) -> RecurrenceSet {
        let mut s = self.clone();
        if s.meter.is_none() {
            // End state, build step 3c: the set's pooled counter when free.
            s.meter = Some(self.pool.meter(self.options.step_budget));
        }
        s
    }

    /// `r`, unless a walk behind it stopped at the step budget.
    fn within_budget<T>(&self, r: Result<T, Error>) -> Result<T, Error> {
        if let Some(m) = &self.meter
            && m.exceeded()
        {
            return Err(Error::StepBudgetExceeded { steps: m.budget() });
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

    /// The full set as raw parts (end state, build step 3c): the same
    /// instances as [`iter`](Self::iter), each as a
    /// [`RawOccurrence`](crate::spec::raw::RawOccurrence). For a single
    /// RRULE with no RDATE, EXDATE or override, no `jiff` value is built
    /// and, away from the zone's transitions, no zone is looked up.
    pub fn iter_parts(&self) -> Result<RawIter, Error> {
        let build = |s: &RecurrenceSet| -> Result<RawIter, Error> {
            Ok(RawIter {
                inner: match s.direct_plan() {
                    Some(p) => RawInner::Direct(Cursor::new(p)),
                    None => RawInner::Set(s.iter()?),
                },
            })
        };
        if self.meter.is_some() {
            return build(self);
        }
        let m = self.metered();
        let r = build(&m);
        let mut it = m.within_budget(r)?;
        it.detach_budget(&self.idle_meter);
        Ok(it)
    }

    /// The keys of the full set ([`Occurrence::key`]), as
    /// [`iter_parts`](Self::iter_parts) produces them.
    pub fn iter_keys(&self) -> Result<RawKeys, Error> {
        Ok(RawKeys(self.iter_parts()?))
    }

    /// [`between_keys`](Self::between_keys) as raw parts (end state, build
    /// step 3c), within the step budget.
    pub fn between_parts(&self, lo: i64, hi: i64) -> Result<Vec<RawOccurrence>, Error> {
        let mut out = Vec::new();
        self.between_raw(lo, hi, |r| out.push(r))?;
        Ok(out)
    }

    /// [`between_keys`](Self::between_keys) as keys only (end state, build
    /// step 3c), within the step budget.
    pub fn between_keys_fast(&self, lo: i64, hi: i64) -> Result<Vec<i64>, Error> {
        let mut out = Vec::new();
        self.between_raw(lo, hi, |r| out.push(r.key()))?;
        Ok(out)
    }

    fn between_raw(&self, lo: i64, hi: i64, mut f: impl FnMut(RawOccurrence)) -> Result<(), Error> {
        let m = self.metered();
        let Some(p) = m.direct_plan() else {
            for o in m.within_budget(m.between_keys_inner(lo, hi, usize::MAX))? {
                f(RawOccurrence::of(&o));
            }
            return Ok(());
        };
        if hi > lo {
            let mut c = cursor_from(p, lo);
            while let Some(r) = c.next_raw() {
                if r.key() >= hi {
                    break;
                }
                if r.key() >= lo {
                    f(r);
                }
            }
        }
        m.within_budget(Ok(()))
    }

    /// The `n`th instance (0-based). One RRULE with a closed form
    /// (ADR-0036) and nothing else answers in O(1) in `n` for a floating,
    /// UTC or DATE DTSTART; for a TZID DTSTART it also visits each zone
    /// transition between DTSTART and the answer, O(t) in those
    /// transitions. With RDATE, EXDATE or THISINSTANCE values added (the
    /// rank adjustment) it takes O(log n) closed-form evaluations. Anything
    /// else takes the 400-year cycle or forward iteration within the step
    /// budget (ADR-0063). `None` when the set has fewer members;
    /// [`nth_or_end`](Self::nth_or_end) also says why.
    pub fn nth(&self, n: u64) -> Result<Option<Occurrence>, Error> {
        Ok(match self.nth_or_end(n)? {
            Nth::Instance(o) => Some(o),
            Nth::End(_) | Nth::Beyond { .. } => None,
        })
    }

    /// The `n`th instance, or why there is none (ADR-0052, ADR-0063):
    ///
    /// * one RRULE with a closed form (ADR-0036) answers without walking,
    ///   with the end reason: O(1) in `n` for a floating, UTC or DATE
    ///   DTSTART, plus O(t) in the zone transitions between DTSTART and the
    ///   answer for a TZID DTSTART; with RDATE, EXDATE or THISINSTANCE
    ///   values added (the rank adjustment), O(log n) closed-form
    ///   evaluations;
    /// * when every RRULE has COUNT and `n` is at or past the members COUNT
    ///   allows, the answer is [`Nth::Beyond`] at once, without walking;
    /// * an index past the set's key span is `Nth::End` with the set's
    ///   [`end_reason`](Self::end_reason);
    /// * anything else walks forward and returns
    ///   [`Error::StepBudgetExceeded`] once
    ///   [`Options::step_budget`] steps have been taken.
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
        // End state, build step 3c (Tier 2): one Gregorian rule of DAILY or
        // coarser counts one 400-year cycle and jumps whole cycles, within
        // the step budget.
        if let Some(p) = self.direct_plan()
            && let Some(r) = crate::access::nth_cycle(&p, n)
        {
            return Ok(match r {
                Ok(o) => Nth::Instance(o),
                Err(why) => Nth::End(why),
            });
        }
        // Tier 3: the step-budgeted forward walk (ADR-0063).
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
        for r in self.rrules.iter() {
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
        for r in self.rdates.iter() {
            let k = r.to_occurrence()?.key();
            lo = lo.min(k);
            hi = hi.max(k);
        }
        if self.plans.len() == self.rrules.len() {
            // End state, build step 3c: the cached plans, no allocation.
            for p in self.plans.iter() {
                hi = hi.max(p.range_end_key());
            }
        } else {
            for p in self.plans()? {
                hi = hi.max(p.range_end_key());
            }
        }
        let span = i128::from(hi) - i128::from(lo) + 1;
        let extra = i128::try_from(self.overrides.len()).unwrap_or(i128::MAX);
        Ok(u64::try_from(span.saturating_add(extra)).unwrap_or(u64::MAX))
    }

    /// The reason [`Iter::end_reason`] reports once the set is exhausted,
    /// without walking every member (ADR-0061). Bounded work:
    ///
    /// * a set (or rule) with at most [`END_PROBE`] members is walked;
    /// * a rule with a closed form answers without walking its members: O(1)
    ///   for a floating, UTC or DATE DTSTART, COUNT included; with a TZID
    ///   DTSTART and COUNT, O(t) in the zone transitions up to instance
    ///   COUNT - 1;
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
            if self.meter.as_ref().is_some_and(Meter::exceeded) {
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
    #[doc(hidden)]
    pub fn nth_is_closed_form(&self) -> bool {
        matches!(self.nth_closed_form(0), Ok(Some(_)))
    }

    /// The access tier and closed form that answers [`nth`](Self::nth) for
    /// this set (end state, build step 3c), for the tests and the
    /// verification report: `"U1"` to `"U4"` and the `"T1-..."` period
    /// forms (Tier 1, ADR-0036), `"RANK"` (Tier 1 with RDATE, EXDATE or
    /// THISINSTANCE overrides), `"CYCLE"` (Tier 2, the 400-year jump), or
    /// `None` (Tier 3, the step-budgeted forward walk). Verification only.
    #[doc(hidden)]
    pub fn access_form(&self) -> Option<&'static str> {
        if self.rrules.len() == 1 && self.plans.len() == 1 && self.direct_plan().is_none() {
            return matches!(self.nth_adjusted(0), Ok(Some(_))).then_some("RANK");
        }
        let p = self.direct_plan()?;
        crate::access::form_name(&p)
    }

    /// Tier 1 rank adjustment (end state, build step 3c): `nth` of one RRULE
    /// with a closed form plus at most [`ADJUST_MAX`] RDATE, EXDATE and
    /// THISINSTANCE override values. The members are the rule's instances
    /// minus the removed keys (EXDATEs and RECURRENCE-IDs that are rule
    /// instances) plus the added ones (RDATEs that are neither rule
    /// instances nor excluded, and the overrides' new starts). The rule's
    /// rank of a key is found by binary search over its closed-form `nth`
    /// (O(log n) closed-form calls, no walk). `None` when it does not
    /// apply, including when an added key equals a member (forward
    /// iteration then decides the order), or when every RRULE has COUNT and
    /// `n` is at or past the member bound (that answer is [`Nth::Beyond`],
    /// decided by the caller).
    fn nth_adjusted(&self, n: u64) -> Result<Option<Result<Occurrence, EndReason>>, Error> {
        use crate::access::nth_uniform;
        let Some(plan) = self.plans.first() else {
            return Ok(None);
        };
        if self.rrules.len() != 1
            || !self.exrules.is_empty()
            || self.rdates.len() + self.exdates.len() + self.overrides.len() > ADJUST_MAX
            || self
                .overrides
                .iter()
                .any(|o| o.range != Range::ThisInstance)
            || nth_uniform(plan, 0).is_none()
            || self.count_bound().is_some_and(|b| n >= b)
        {
            return Ok(None);
        }
        // Key of rule instance `m`, or `None` past the rule's end.
        let key_at =
            |m: u64| -> Option<Option<i64>> { Some(nth_uniform(plan, m)?.ok().map(|o| o.key())) };
        // Rule instances with key below `x`.
        let below = |x: i64| -> Option<u64> {
            let (mut lo, mut hi, mut step) = (0u64, 0u64, 1u64);
            while let Some(k) = key_at(hi)? {
                if k >= x {
                    break;
                }
                lo = hi + 1;
                hi = hi.checked_add(step)?;
                step = step.checked_mul(2)?;
            }
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                match key_at(mid)? {
                    Some(k) if k < x => lo = mid + 1,
                    _ => hi = mid,
                }
            }
            Some(lo)
        };
        let in_rule = |x: i64| -> Option<bool> { Some(key_at(below(x)?)? == Some(x)) };
        let mut ex: Vec<i64> = Vec::new();
        for e in self.exdates.iter() {
            ex.push(e.to_occurrence()?.key());
        }
        let mut removed: Vec<i64> = Vec::new();
        let mut adds: Vec<(i64, Occurrence)> = Vec::new();
        for &e in &ex {
            let Some(hit) = in_rule(e) else {
                return Ok(None);
            };
            if hit && !removed.contains(&e) {
                removed.push(e);
            }
        }
        for r in self.rdates.iter() {
            let o = r.to_occurrence()?;
            let k = o.key();
            let Some(hit) = in_rule(k) else {
                return Ok(None);
            };
            if !hit && !ex.contains(&k) && adds.iter().all(|(a, _)| *a != k) {
                adds.push((k, o));
            }
        }
        for o in self.overrides.iter() {
            let rid = o.recurrence_id.to_occurrence()?.key();
            let Some(hit) = in_rule(rid) else {
                return Ok(None);
            };
            if hit && !removed.contains(&rid) {
                removed.push(rid);
            } else if let Some(i) = adds.iter().position(|(a, _)| *a == rid) {
                adds.remove(i);
            } else {
                return Ok(None);
            }
            if let Some(start) = &o.start {
                let st = start.to_occurrence()?;
                adds.push((st.key(), st));
            }
        }
        adds.sort_by_key(|(k, _)| *k);
        removed.sort_unstable();
        // Added keys must be distinct from each other and from the members
        // that stay; ties are left to forward iteration.
        if adds.windows(2).any(|w| w[0].0 == w[1].0) {
            return Ok(None);
        }
        for (k, _) in &adds {
            let Some(hit) = in_rule(*k) else {
                return Ok(None);
            };
            if hit && !removed.contains(k) {
                return Ok(None);
            }
        }
        let cnt = |v: &[i64], x: i64, incl: bool| {
            v.iter().filter(|&&r| r < x || (incl && r == x)).count() as u64
        };
        // An added value is member n when n members come before it.
        for (j, (k, o)) in adds.iter().enumerate() {
            let Some(b) = below(*k) else {
                return Ok(None);
            };
            if j as u64 + b - cnt(&removed, *k, false) == n {
                return Ok(Some(Ok(o.clone())));
            }
        }
        // Otherwise a rule instance: the smallest m whose members up to and
        // including rule instance m number more than n.
        let add_keys: Vec<i64> = adds.iter().map(|(k, _)| *k).collect();
        let reached = |m: u64| -> Option<bool> {
            Some(match key_at(m)? {
                None => true,
                Some(k) => (m + 1 - cnt(&removed, k, true) + cnt(&add_keys, k, true)) > n,
            })
        };
        let (mut lo, mut hi, mut step) = (0u64, 0u64, 1u64);
        loop {
            let Some(r) = reached(hi) else {
                return Ok(None);
            };
            if r {
                break;
            }
            lo = hi + 1;
            let Some(h) = hi.checked_add(step) else {
                return Ok(None);
            };
            hi = h;
            step = step.saturating_mul(2);
        }
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match reached(mid) {
                Some(true) => hi = mid,
                Some(false) => lo = mid + 1,
                None => return Ok(None),
            }
        }
        Ok(match nth_uniform(plan, lo) {
            Some(Ok(o)) if removed.contains(&o.key()) => None,
            other => other,
        })
    }

    fn nth_closed_form(&self, n: u64) -> Result<Option<Result<Occurrence, EndReason>>, Error> {
        if self.rrules.len() != 1 {
            return Ok(None);
        }
        if !self.rdates.is_empty()
            || !self.exdates.is_empty()
            || !self.exrules.is_empty()
            || !self.overrides.is_empty()
        {
            // End state, build step 3c: the rank adjustment.
            return self.nth_adjusted(n);
        }
        // End state, build step 3c: the cached plan, no allocation.
        let Some(plan) = self.plans.first() else {
            let plan = self.plans()?.remove(0);
            return Ok(crate::access::nth_uniform(&plan, n));
        };
        Ok(crate::access::nth_uniform(plan, n))
    }

    /// The set in descending order. Needs a bounded set (every RRULE with
    /// COUNT or UNTIL); otherwise use [`iter_rev_from`](Self::iter_rev_from).
    pub fn iter_rev(&self) -> Result<RevIter, Error> {
        if !self.bounded() {
            return Err(Error::Unbounded);
        }
        if self.counted() || !self.overrides.is_empty() {
            // ADR-0063: collected forward within the step budget.
            let m = self.metered();
            let r = m.iter().map(|it| it.collect::<Vec<Occurrence>>());
            let mut v = m.within_budget(r)?;
            v.reverse();
            return Ok(RevIter {
                inner: RevInner::Collected(v.into_iter()),
            });
        }
        self.rev_streams(i64::MAX)
    }

    /// [`iter_rev_from`](Self::iter_rev_from) with each instance's
    /// RECURRENCE-ID (ADR-0037): instances starting strictly before `t`,
    /// in descending order.
    pub fn instances_rev_from(&self, t: &Stamp) -> Result<InstancesRev, Error> {
        if self.overrides.is_empty() {
            return Ok(InstancesRev {
                inner: InstancesRevInner::Plain(self.iter_rev_from(t)?),
            });
        }
        let k = self.key_of(t)?;
        // ADR-0063: collected forward within the step budget.
        let m = self.metered();
        let r = m.instances().map(|it| {
            it.take_while(|i| i.start.key() < k)
                .collect::<Vec<Instance>>()
        });
        let mut v = m.within_budget(r)?;
        v.reverse();
        Ok(InstancesRev {
            inner: InstancesRevInner::Collected(v.into_iter()),
        })
    }

    /// Instances starting strictly before `t`, in descending order.
    pub fn iter_rev_from(&self, t: &Stamp) -> Result<RevIter, Error> {
        let k = self.key_of(t)?;
        if self.counted() || !self.overrides.is_empty() {
            // ADR-0063: collected forward within the step budget.
            let m = self.metered();
            let r = m
                .iter()
                .map(|it| it.take_while(|o| o.key() < k).collect::<Vec<Occurrence>>());
            let mut v = m.within_budget(r)?;
            v.reverse();
            return Ok(RevIter {
                inner: RevInner::Collected(v.into_iter()),
            });
        }
        self.rev_streams(k - 1)
    }

    fn rev_streams(&self, hi: i64) -> Result<RevIter, Error> {
        if self.meter.is_none() {
            let m = self.metered();
            let r = m.rev_streams(hi);
            let mut it = m.within_budget(r)?;
            it.detach_budget(&self.idle_meter);
            return Ok(it);
        }
        let plans = self.plans()?;
        let mut streams: Vec<Box<dyn RevStream>> = Vec::new();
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
        let mut ex: BTreeSet<i64> = self
            .exdates
            .iter()
            .map(|e| e.to_occurrence().map(|o| o.key()))
            .collect::<Result<_, _>>()?;
        // End state, build step 4: an EXRULE with COUNT is walked forward
        // (the reverse cursor does not apply COUNT), one without in reverse.
        let mut exrev: Vec<(Box<dyn RevStream>, Option<i64>)> = Vec::new();
        for p in self.explans()? {
            if p.count.is_some() {
                ex.extend(Cursor::new(p).map(|o| o.key()).take_while(|&k| k <= hi));
            } else {
                let mut s: Box<dyn RevStream> = Box::new(RevCursor::new(p, hi));
                let head = s.next().map(|o| o.key());
                exrev.push((s, head));
            }
        }
        let mut merge = MergeDesc::new(streams, ex);
        merge.exrev = exrev;
        Ok(RevIter {
            inner: RevInner::Merge(merge),
        })
    }
}

/// The recurrence set in order (DTSTART + RRULE + RDATE − EXDATE, with
/// overrides applied). Once it returns `None`, [`end_reason`](Self::end_reason)
/// says why (ADR-0052).
#[derive(Debug)]
pub struct Iter {
    inner: Instances,
}

impl Iter {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        self.inner.end_reason()
    }

    fn detach_budget(&mut self, idle: &Meter) {
        self.inner.detach_budget(idle);
    }
}

impl Iterator for Iter {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        self.inner.next().map(|i| i.start)
    }
}

/// The set in order as raw parts; see
/// [`RecurrenceSet::iter_parts`] (end state, build step 3c).
#[derive(Debug)]
pub struct RawIter {
    inner: RawInner,
}

// As `InstancesInner`: the cursor is unboxed on purpose.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum RawInner {
    Direct(Cursor),
    Set(Iter),
}

impl RawIter {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        match &self.inner {
            RawInner::Direct(c) => c.end_reason(),
            RawInner::Set(i) => i.end_reason(),
        }
    }

    fn detach_budget(&mut self, idle: &Meter) {
        match &mut self.inner {
            RawInner::Direct(c) => c.detach_budget(idle),
            RawInner::Set(i) => i.detach_budget(idle),
        }
    }
}

impl Iterator for RawIter {
    type Item = RawOccurrence;
    fn next(&mut self) -> Option<RawOccurrence> {
        match &mut self.inner {
            RawInner::Direct(c) => c.next_raw(),
            RawInner::Set(i) => i.next().map(|o| RawOccurrence::of(&o)),
        }
    }
}

impl core::iter::FusedIterator for RawIter {}

/// The keys of the set in order; see [`RecurrenceSet::iter_keys`] (end
/// state, build step 3c).
#[derive(Debug)]
pub struct RawKeys(RawIter);

impl RawKeys {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        self.0.end_reason()
    }
}

impl Iterator for RawKeys {
    type Item = i64;
    fn next(&mut self) -> Option<i64> {
        self.0.next().map(|r| r.key())
    }
}

impl core::iter::FusedIterator for RawKeys {}

/// The set with each instance's RECURRENCE-ID; see [`Iter`].
#[derive(Debug)]
pub struct Instances {
    inner: InstancesInner,
}

// End state, build step 3c: the single-stream cursor is held unboxed on
// purpose (spec section 1), so iterating needs no heap; its ring of
// waiting instances makes it the large variant.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum InstancesInner {
    Direct(Cursor),
    Base(SetIter),
    Overrides(Box<OverrideIter>),
}

impl Instances {
    /// Why the set ended; `None` until the iterator has returned `None`.
    pub fn end_reason(&self) -> Option<EndReason> {
        match &self.inner {
            InstancesInner::Direct(c) => c.end_reason(),
            InstancesInner::Base(b) => b.end_reason(),
            InstancesInner::Overrides(o) => o.end_reason(),
        }
    }

    fn detach_budget(&mut self, idle: &Meter) {
        match &mut self.inner {
            InstancesInner::Direct(c) => c.detach_budget(idle),
            InstancesInner::Base(b) => b.detach_budget(idle),
            InstancesInner::Overrides(o) => o.detach_budget(idle),
        }
    }
}

impl Iterator for Instances {
    type Item = Instance;
    fn next(&mut self) -> Option<Instance> {
        match &mut self.inner {
            InstancesInner::Direct(c) => c.next().map(Instance::unmoved),
            InstancesInner::Base(b) => b.next().map(Instance::unmoved),
            InstancesInner::Overrides(o) => o.next(),
        }
    }
}

/// A cursor for one rule starting near key `lo_key`. A rule with COUNT
/// starts there only when the number of its instances before that period
/// is known in closed form (ADR-0063, B6); otherwise it starts at DTSTART.
fn cursor_from(p: Plan, lo_key: i64) -> Cursor {
    let (civil_lo, _) = p.civil_window(lo_key, lo_key);
    // ADR-0052: a window past the range starts at the last representable
    // period, which then ends at the range.
    let k0 = Gen::new(p.clone()).last_index_at_or_before(civil_lo) - 1;
    if p.count.is_none() {
        // End state, build step 3: a period of more than a chunk of
        // candidates starts at the window's civil bound.
        return Cursor::starting_at(p, k0, false).skipping_below(civil_lo);
    }
    match crate::access::instances_before_period(&p, k0) {
        Some(before) if k0 >= 1 => Cursor::starting_counted(p, k0, before),
        _ => Cursor::new(p),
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

/// RDATE, EXDATE and override values the Tier 1 rank adjustment takes at
/// most (end state, build step 3c); larger lists walk.
const ADJUST_MAX: usize = 64;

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
#[derive(Debug)]
pub struct SetIter {
    heap: BinaryHeap<Reverse<(i64, usize)>>,
    streams: Streams,
    heads: Vec<Option<Occurrence>>,
    rules: usize,
    ex: BTreeSet<i64>,
    /// EXRULE streams with their next key (end state, build step 4).
    exrules: Vec<(Cursor, Option<i64>)>,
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
            exrules: Vec::new(),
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

    fn detach_budget(&mut self, idle: &Meter) {
        for s in &mut self.streams {
            s.detach_budget(idle);
        }
        for (c, _) in &mut self.exrules {
            c.detach_budget(idle);
        }
    }
}

impl SetIter {
    /// Whether an EXRULE produces key `k`; keys arrive in ascending order,
    /// so each EXRULE stream only moves forward.
    fn exruled(&mut self, k: i64) -> bool {
        let mut hit = false;
        for (s, head) in self.exrules.iter_mut() {
            while head.is_some_and(|h| h < k) {
                *head = s.next().map(|o| o.key());
            }
            hit |= *head == Some(k);
        }
        hit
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
            if self.last == Some(k) || self.ex.contains(&k) || self.exruled(k) {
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
#[derive(Debug)]
struct MergeDesc {
    heap: BinaryHeap<(i64, Reverse<usize>)>,
    streams: Vec<Box<dyn RevStream>>,
    heads: Vec<Option<Occurrence>>,
    ex: BTreeSet<i64>,
    /// Descending EXRULE streams with their next key (build step 4).
    exrev: Vec<(Box<dyn RevStream>, Option<i64>)>,
    last: Option<i64>,
}

impl MergeDesc {
    fn new(streams: Vec<Box<dyn RevStream>>, ex: BTreeSet<i64>) -> MergeDesc {
        let mut streams = streams;
        let mut heads = Vec::with_capacity(streams.len());
        let mut heap = BinaryHeap::new();
        for (i, s) in streams.iter_mut().enumerate() {
            let h = s.next();
            if let Some(o) = &h {
                heap.push((o.key(), Reverse(i)));
            }
            heads.push(h);
        }
        MergeDesc {
            heap,
            streams,
            heads,
            ex,
            exrev: Vec::new(),
            last: None,
        }
    }
}

impl MergeDesc {
    fn detach_budget(&mut self, idle: &Meter) {
        for s in &mut self.streams {
            s.detach_budget(idle);
        }
        for (s, _) in &mut self.exrev {
            s.detach_budget(idle);
        }
    }

    /// [`SetIter::exruled`] for descending keys.
    fn exruled(&mut self, k: i64) -> bool {
        let mut hit = false;
        for (s, head) in self.exrev.iter_mut() {
            while head.is_some_and(|h| h > k) {
                *head = s.next().map(|o| o.key());
            }
            hit |= *head == Some(k);
        }
        hit
    }
}

impl Iterator for MergeDesc {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        while let Some((k, Reverse(i))) = self.heap.pop() {
            // INVARIANT: a stream is in the heap only while `heads[i]` holds
            // its next value.
            let next = self.streams[i].next();
            let o = core::mem::replace(&mut self.heads[i], next).expect("peeked");
            if let Some(n) = &self.heads[i] {
                self.heap.push((n.key(), Reverse(i)));
            }
            if self.last == Some(k) || self.ex.contains(&k) || self.exruled(k) {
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

#[derive(Debug)]
struct OverrideIter {
    /// ADR-0063 (B5): keyed by (start, RECURRENCE-ID), so two instances
    /// that start at the same time are both kept, in RECURRENCE-ID order.
    pending: BTreeMap<(i64, i64), Instance>,
    base: SetIter,
    base_head: Option<Occurrence>,
    /// An instance was shifted past the supported range (ADR-0056).
    range_end: bool,
    done: bool,
    /// RECURRENCE-IDs of the base instances that THISINSTANCE overrides
    /// (moved or cancelled) replace.
    singles: BTreeSet<i64>,
    /// Sorted by start; taken from the front (end state, build step 3:
    /// a deque, so taking one is O(1) instead of shifting the rest).
    moved: VecDeque<Instance>,
    shifts: Vec<Shift>,
    kind: Kind,
    max_shift: i64,
}

impl OverrideIter {
    fn new(set: &RecurrenceSet) -> Result<OverrideIter, Error> {
        OverrideIter::from_key(set, None)
    }

    /// The overridden set, its base walk starting at DTSTART, or (with
    /// `lo`) near key `lo - max_shift` (end state, build step 3c). Every
    /// instance it yields at or after `lo` is one the walk from DTSTART
    /// yields:
    ///
    /// * a base instance with key `b` below `lo - max_shift` starts below
    ///   `lo` after any THISANDFUTURE shift: the shift moves its local time
    ///   by `delta` and its instant by `delta` plus the change of offset,
    ///   and `max_shift` is the largest `|delta|` plus 52 hours, more than
    ///   any two offsets differ (`2 x 26` hours);
    /// * which shift governs a base instance, and whether a THISINSTANCE
    ///   override removes it, depends only on its own key and the override
    ///   list, never on the instances before it;
    /// * the moved THISINSTANCE instances are listed from the overrides,
    ///   not from the base walk, so all of them are still produced;
    /// * the base walk itself starts with `cursor_from`, which with COUNT
    ///   starts at a later period only when the instances before it are
    ///   known in closed form (ADR-0063, B6), and RDATE and EXDATE are
    ///   merged as from DTSTART.
    ///
    /// An instance shifted past the supported range ends the set
    /// (ADR-0056); one below `lo - max_shift` would have started below `lo`,
    /// so it cannot be past the range unless `lo` is, and then the window
    /// is empty either way.
    fn from_key(set: &RecurrenceSet, lo: Option<i64>) -> Result<OverrideIter, Error> {
        let kind = set.dtstart.kind();
        let mut singles = BTreeSet::new();
        let mut shifts = Vec::new();
        let mut moved = Vec::new();
        for o in set.overrides.iter() {
            let rid = o.recurrence_id.to_occurrence()?;
            let Some(new) = &o.start else {
                // Cancelled: the base instance is dropped, nothing is added.
                singles.insert(rid.key());
                continue;
            };
            let new = new.to_occurrence()?;
            match o.range {
                Range::ThisInstance => {
                    singles.insert(rid.key());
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
        let mut base = match lo {
            None => set.base_iter()?,
            Some(lo) => {
                let from = lo.saturating_sub(max_shift);
                set.merge_base(set.rule_streams_from(from)?, Some(from))?
            }
        };
        let base_head = base.next();
        Ok(OverrideIter {
            pending: BTreeMap::new(),
            base,
            base_head,
            range_end: false,
            done: false,
            singles,
            moved: moved.into(),
            shifts,
            kind,
            max_shift,
        })
    }

    fn transform(&mut self, o: Occurrence) -> Option<Instance> {
        let k = o.key();
        if self.singles.contains(&k) {
            return None; // emitted from `moved`, or cancelled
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

    fn detach_budget(&mut self, idle: &Meter) {
        self.base.detach_budget(idle);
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
            while self
                .moved
                .front()
                .is_some_and(|m| horizon.is_none_or(|h| m.start.key() < h))
            {
                if let Some(m) = self.moved.pop_front() {
                    self.pending
                        .insert((m.start.key(), m.recurrence_id.key()), m);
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

/// A reverse stream merged by [`MergeDesc`].
trait RevStream: Iterator<Item = Occurrence> + Send + Sync + core::fmt::Debug {
    fn detach_budget(&mut self, _idle: &Meter) {}
}

impl RevStream for RevCursor {
    fn detach_budget(&mut self, idle: &Meter) {
        RevCursor::detach_budget(self, idle);
    }
}

impl RevStream for core::iter::Once<Occurrence> {}
impl RevStream for vec::IntoIter<Occurrence> {}

/// The set in descending order, from [`RecurrenceSet::iter_rev`] or
/// [`RecurrenceSet::iter_rev_from`]. A concrete type (it was a boxed
/// `dyn Iterator` before the end state), so it is `Send + Sync + Debug`
/// and a [`FusedIterator`](core::iter::FusedIterator).
#[derive(Debug)]
pub struct RevIter {
    inner: RevInner,
}

impl RevIter {
    fn detach_budget(&mut self, idle: &Meter) {
        if let RevInner::Merge(m) = &mut self.inner {
            m.detach_budget(idle);
        }
    }
}

#[derive(Debug)]
enum RevInner {
    /// Collected forward within the step budget, then reversed.
    Collected(vec::IntoIter<Occurrence>),
    /// Merged lazily from reverse cursors.
    Merge(MergeDesc),
}

impl Iterator for RevIter {
    type Item = Occurrence;
    fn next(&mut self) -> Option<Occurrence> {
        match &mut self.inner {
            RevInner::Collected(v) => v.next(),
            RevInner::Merge(m) => m.next(),
        }
    }
}

// Each returns `None` forever once it has returned `None`: the merges keep
// an empty heap, and the override walk keeps `done` with nothing pending.
impl core::iter::FusedIterator for RevIter {}
impl core::iter::FusedIterator for Iter {}
impl core::iter::FusedIterator for Instances {}
impl core::iter::FusedIterator for SetIter {}

/// The set in descending order with each instance's RECURRENCE-ID, from
/// [`RecurrenceSet::instances_rev`].
#[derive(Debug)]
pub struct InstancesRev {
    inner: InstancesRevInner,
}

#[derive(Debug)]
enum InstancesRevInner {
    /// No overrides: every RECURRENCE-ID is the start.
    Plain(RevIter),
    /// With overrides: collected forward within the step budget, reversed.
    Collected(vec::IntoIter<Instance>),
}

impl Iterator for InstancesRev {
    type Item = Instance;
    fn next(&mut self) -> Option<Instance> {
        match &mut self.inner {
            InstancesRevInner::Plain(r) => r.next().map(Instance::unmoved),
            InstancesRevInner::Collected(v) => v.next(),
        }
    }
}

impl core::iter::FusedIterator for InstancesRev {}
