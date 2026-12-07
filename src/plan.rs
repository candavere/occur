// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! A rule bound to its DTSTART and calendar: DTSTART-dependent validation,
//! the "derived from DTSTART" defaults, and the shared final step that
//! turns a civil candidate into an occurrence.
//!
//! Nothing in this module expands or limits candidates; the two
//! expansion strategies that must agree (`cursor.rs`, `oracle.rs`) each do that (ADR-0011).

use crate::calendar::{CalDate, Calendar, MonthId};
use crate::civil::{DateTime, Weekday};
use crate::compat::{
    Compat, DtstartPolicy, InferencePolicy, LeapSecondPolicy, UntilPolicy, WeekPolicy,
};
use crate::error::Error;
use crate::kernels::Skip;
use crate::rule::{ByDay, Freq, Rule, Until};
use crate::tz::{self, Transition};
use crate::value::{Kind, Occurrence, Stamp};
use alloc::format;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

/// How a rule-generated local time that falls in a DST gap is handled
/// (ADR-0005).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GapPolicy {
    /// RFC 5545 as amended by verified erratum 4271 (the default): the
    /// instance is kept and "handled as specified in Section 3.3.5", i.e.
    /// interpreted using the UTC offset before the gap. It counts toward
    /// COUNT like any other instance (ADR-0008).
    #[default]
    Shift,
    /// Opt-in compatibility mode with the pre-erratum text of §3.3.10: the
    /// instance is ignored and not counted.
    Skip,
}

/// Normalised rule parts. An empty `hours`/`minutes`/`seconds` list means
/// "any" and only occurs when FREQ is at least that fine.
#[derive(Clone, Debug)]
pub(crate) struct Spec {
    pub freq: Freq,
    pub interval: i64,
    pub wkst: Weekday,
    pub seconds: Vec<u8>,
    pub minutes: Vec<u8>,
    pub hours: Vec<u8>,
    pub by_day: Vec<ByDay>,
    pub by_month_day: Vec<i16>,
    pub by_year_day: Vec<i16>,
    pub by_week_no: Vec<i8>,
    pub by_month: Vec<MonthId>,
    pub by_set_pos: Vec<i16>,
    /// DTSTART as a civil date-time (midnight for DATE values).
    pub start: DateTime,
    /// DTSTART's date in the rule's calendar.
    pub start_cal: CalDate,
    pub cal: Arc<dyn Calendar>,
    /// RFC 7529 SKIP (OMIT when absent, which is RFC 5545 behaviour).
    pub skip: Skip,
    /// No candidate can match: every BYSECOND value was 60 under
    /// `LeapSecondPolicy::NoSecond60` (end state, build step 4).
    pub never: bool,
    /// FREQ=YEARLY with BYWEEKNO under `WeekPolicy::WeekNumberingYear`:
    /// the periods are week-numbering years (Gregorian only, ADR-0033),
    /// counted from the one holding DTSTART (owner decision of
    /// 2026-12-03 on ADR-0023).
    pub week_years: bool,
}

impl Spec {
    /// RFC 7529 §4.1 applies the month skip right after BYMONTH, which
    /// only produces months (and so can only produce invalid ones) when it
    /// expands: FREQ=YEARLY (ADR-0031).
    pub fn month_skip_applies(&self) -> bool {
        self.freq == Freq::Yearly && self.skip != Skip::Omit
    }

    /// The day skip follows BYMONTHDAY, which only produces dates (and so
    /// can only produce invalid ones) when it expands: MONTHLY, and YEARLY
    /// without BYYEARDAY or BYWEEKNO (ADR-0031, RFC 5545 expand/limit
    /// table).
    pub fn monthday_expands(&self) -> bool {
        self.freq == Freq::Monthly
            || (self.freq == Freq::Yearly
                && self.by_year_day.is_empty()
                && self.by_week_no.is_empty())
    }
}

/// Everything an expansion strategy needs.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    /// Shared, so a plan clones without allocating (end state, build
    /// step 3c).
    pub spec: Arc<Spec>,
    pub count: Option<u32>,
    /// Inclusive bound on [`Occurrence::key`].
    pub until_key: Option<i64>,
    pub kind: Kind,
    pub gap: GapPolicy,
    pub dtstart: Occurrence,
    pub dtstart_key: i64,
    /// DTSTART lies outside the years the rule's calendar supports, so the
    /// rule contributes DTSTART alone and ends at the range (ADR-0052).
    pub start_out_of_range: bool,
    /// The step budget of the public call this plan serves (ADR-0063).
    pub meter: crate::steps::Meter,
    /// DTSTART is an instance even when the rule does not produce it
    /// (ADR-0009; `false` under `DtstartPolicy::OnlyIfMatching` and for an
    /// EXRULE, end state, build step 4).
    pub dtstart_always: bool,
}

/// The key of an UNTIL whose value type differs from DTSTART's, under
/// [`UntilPolicy::LocalInStartZone`] or [`UntilPolicy::Lenient`] (end
/// state, build step 4). A mismatch the policy does not cover is the
/// strict error.
fn lenient_until_key(u: Until, k: &Kind, policy: UntilPolicy) -> Result<Option<i64>, Error> {
    let lenient = policy == UntilPolicy::Lenient;
    let local_in = |dt: DateTime, tz: &jiff::tz::TimeZone| -> Result<i64, Error> {
        Ok(tz::resolve(dt, tz)?.zoned.timestamp().as_second())
    };
    Ok(Some(match (u, k) {
        // RFC 8984: a local UNTIL in DTSTART's zone.
        (Until::Floating(dt), Kind::Zoned(tz)) => local_in(dt, tz)?,
        (Until::Floating(dt), Kind::Utc) => dt.civil_seconds(),
        (Until::Floating(dt), Kind::Date) => dt.civil_seconds(),
        // The sources compare as if DTSTART were UTC (corpus rule 2).
        (Until::Utc(dt), Kind::Floating | Kind::Date) if lenient => dt.civil_seconds(),
        (Until::Date(d), Kind::Floating | Kind::Utc) if lenient => d.days() * 86_400,
        (Until::Date(d), Kind::Zoned(tz)) if lenient => local_in(DateTime::midnight(d), tz)?,
        (u, k) => {
            return Err(Error::value(format!(
                "UNTIL {u:?} does not match DTSTART kind {k:?} (§3.3.10: same value \
                 type; local time with floating DTSTART; UTC with UTC or TZID DTSTART)"
            )));
        }
    }))
}

/// Instances after this Gregorian year are never produced (ADR-0052).
pub(crate) use crate::range::MAX_YEAR;

impl Plan {
    pub fn new(
        rule: &Rule,
        dtstart: &Stamp,
        gap: GapPolicy,
        cal: Arc<dyn Calendar>,
    ) -> Result<Plan, Error> {
        Plan::with_compat(rule, dtstart, &Compat::strict().with_gap(gap), cal)
    }

    /// A plan under the compatibility policies of `compat` (end state,
    /// build step 4). [`Compat::strict`] gives exactly [`Plan::new`].
    pub fn with_compat(
        rule: &Rule,
        dtstart: &Stamp,
        compat: &Compat,
        cal: Arc<dyn Calendar>,
    ) -> Result<Plan, Error> {
        let gap = compat.gap();
        // ADR-0063 (B2): every Plan comes from a checked rule, whatever
        // built the Rule value, so INTERVAL=0 and the other MUST NOTs can
        // never reach the period arithmetic.
        rule.check()?;
        let kind = dtstart.kind();
        let is_date = matches!(kind, Kind::Date);
        if is_date && rule.freq < Freq::Daily {
            // ADR-0026: RFC 5545 does not define sub-daily recurrence of a
            // DATE value.
            return Err(Error::rule(
                "FREQ finer than DAILY is not defined for a DATE DTSTART",
            ));
        }
        check_calendar_ranges(rule, cal.as_ref())?;
        // ADR-0012, ADR-0017: UNTIL must match DTSTART's kind; compared by instant for
        // UTC / zoned DTSTART and by civil time for floating DTSTART.
        let until_key = match (&rule.until, &kind) {
            (None, _) => None,
            (Some(Until::Date(d)), Kind::Date) => Some(d.days() * 86_400),
            (Some(Until::Floating(dt)), Kind::Floating) => Some(dt.civil_seconds()),
            (Some(Until::Utc(dt)), Kind::Utc | Kind::Zoned(_)) => Some(dt.civil_seconds()),
            // End state, build step 4: the opt-in UntilPolicy readings.
            (Some(u), k) if compat.until() != UntilPolicy::Strict => {
                lenient_until_key(*u, k, compat.until())?
            }
            (Some(u), k) => {
                return Err(Error::value(format!(
                    "UNTIL {u:?} does not match DTSTART kind {k:?} (§3.3.10: same value \
                     type; local time with floating DTSTART; UTC with UTC or TZID DTSTART)"
                )));
            }
        };
        let start = dtstart.civil();
        // ADR-0052: a representable DTSTART is always valid. When the rule's
        // calendar cannot express it, the rule yields DTSTART alone and ends
        // at the supported range.
        let (start_cal, start_out_of_range) = match cal.date_from_days(start.date.days()) {
            Ok(cd) => (cd, false),
            Err(_) => (
                CalDate {
                    year: start.date.year,
                    month: MonthId::new(start.date.month),
                    day: start.date.day,
                },
                true,
            ),
        };
        let mut spec = Spec {
            freq: rule.freq,
            interval: rule.interval as i64,
            wkst: rule.wkst,
            // ADR-0026, §3.3.10: BYSECOND, BYMINUTE and BYHOUR "MUST be
            // ignored" when DTSTART is a DATE.
            seconds: if is_date {
                vec![]
            } else {
                rule.by_second.clone()
            },
            minutes: if is_date {
                vec![]
            } else {
                rule.by_minute.clone()
            },
            hours: if is_date {
                vec![]
            } else {
                rule.by_hour.clone()
            },
            by_day: rule.by_day.clone(),
            by_month_day: rule.by_month_day.clone(),
            by_year_day: rule.by_year_day.clone(),
            by_week_no: rule.by_week_no.clone(),
            by_month: rule.by_month.clone(),
            by_set_pos: rule.by_set_pos.clone(),
            start,
            start_cal,
            cal,
            skip: rule.skip.unwrap_or(Skip::Omit),
            never: false,
            week_years: compat.week() == WeekPolicy::WeekNumberingYear
                && rule.freq == Freq::Yearly
                && !rule.by_week_no.is_empty(),
        };
        // ADR-0025 and its build step 4 amendment: BYSECOND=60 is 59 by
        // default (a parsed or built rule already says 59), or matches no
        // second under LeapSecondPolicy::NoSecond60.
        if spec.seconds.contains(&60) {
            match compat.leap_second() {
                LeapSecondPolicy::NoSecond60 => {
                    spec.seconds.retain(|&s| s != 60);
                    spec.never = spec.seconds.is_empty();
                    if spec.never {
                        // Any valid second; `never` keeps every period empty.
                        spec.seconds = vec![0];
                    }
                }
                _ => {
                    for s in spec.seconds.iter_mut() {
                        *s = (*s).min(59);
                    }
                    spec.seconds.dedup();
                }
            }
        }
        // ADR-0024, §3.3.10: "Information, not contained in the rule,
        // necessary to determine the various recurrence instance start time
        // and dates are derived from the Start Time ("DTSTART") component
        // attribute."
        if spec.seconds.is_empty() && spec.freq > Freq::Secondly {
            spec.seconds = vec![start.second];
        }
        if spec.minutes.is_empty() && spec.freq > Freq::Minutely {
            spec.minutes = vec![start.minute];
        }
        if spec.hours.is_empty() && spec.freq > Freq::Hourly {
            spec.hours = vec![start.hour];
        }
        let no_day_parts = spec.by_day.is_empty()
            && spec.by_month_day.is_empty()
            && spec.by_year_day.is_empty()
            && spec.by_week_no.is_empty();
        if compat.inference() == InferencePolicy::Rfc8984 {
            // RFC 8984 §4.3.3.1 rule 3 (opt-in; the conditions are read on
            // the rule as written, before any part is added).
            let every = |weekday| ByDay {
                ordinal: None,
                weekday,
            };
            match spec.freq {
                Freq::Weekly if spec.by_day.is_empty() => {
                    spec.by_day = vec![every(start.date.weekday())];
                }
                Freq::Monthly if spec.by_day.is_empty() && spec.by_month_day.is_empty() => {
                    spec.by_month_day = vec![start_cal.day as i16];
                }
                Freq::Yearly if spec.by_year_day.is_empty() => {
                    let (month, monthday, weekno, day) = (
                        spec.by_month.is_empty(),
                        spec.by_month_day.is_empty(),
                        spec.by_week_no.is_empty(),
                        spec.by_day.is_empty(),
                    );
                    if month && weekno && (!monthday || day) {
                        spec.by_month = vec![start_cal.month];
                    }
                    if monthday && weekno && day {
                        spec.by_month_day = vec![start_cal.day as i16];
                    }
                    if !weekno && monthday && day {
                        spec.by_day = vec![every(start.date.weekday())];
                    }
                }
                _ => {}
            }
        } else if no_day_parts {
            // Day-of-month and month come from DTSTART in the rule's own
            // calendar (RFC 7529 §3 step 1: DTSTART is converted first).
            match spec.freq {
                Freq::Yearly => {
                    spec.by_month_day = vec![start_cal.day as i16];
                    if spec.by_month.is_empty() {
                        spec.by_month = vec![start_cal.month];
                    }
                }
                Freq::Monthly => spec.by_month_day = vec![start_cal.day as i16],
                Freq::Weekly => {
                    spec.by_day = vec![ByDay {
                        ordinal: None,
                        weekday: start.date.weekday(),
                    }]
                }
                _ => {}
            }
        }
        let dtstart_occ = dtstart.to_occurrence()?;
        Ok(Plan {
            spec: Arc::new(spec),
            count: rule.count,
            until_key,
            kind,
            gap,
            dtstart_key: dtstart_occ.key(),
            dtstart: dtstart_occ,
            start_out_of_range,
            meter: crate::steps::Meter::with_budget(crate::steps::DEFAULT_STEP_BUDGET),
            dtstart_always: compat.dtstart() == DtstartPolicy::Always,
        })
    }

    /// Whether the closed forms and the counted seeks of `access.rs` may
    /// answer for this plan. They are derived for Occur's default
    /// semantics, so a plan under a policy that changes which candidates
    /// are members (or how DTSTART counts) takes the step-budgeted walk
    /// (end state, build step 4).
    pub(crate) fn closed_forms_ok(&self) -> bool {
        // Owner decision of 2026-12-03: the closed forms are derived for
        // calendar-year YEARLY periods, so week-numbering-year periods take
        // the walk too.
        self.dtstart_always && !self.spec.never && !self.spec.week_years
    }

    /// Whether a candidate key is exempt from UNTIL: DTSTART, when it is
    /// always an instance (ADR-0009).
    pub(crate) fn until_exempt(&self, key: i64) -> bool {
        self.dtstart_always && key == self.dtstart_key
    }

    /// The largest key an occurrence of this plan can have (ADR-0052):
    /// [`MAX_CIVIL`](crate::range::MAX_CIVIL) in the value's own frame,
    /// or jiff's largest instant for zoned values, which is always the
    /// earlier of the two for them.
    pub fn range_end_key(&self) -> i64 {
        match self.kind {
            Kind::Zoned(_) => crate::range::max_instant(),
            Kind::Date => crate::range::MAX_CIVIL.date.days() * 86_400,
            _ => crate::range::MAX_CIVIL.civil_seconds(),
        }
    }

    /// Upper bound on the candidates one FREQ period can hold before
    /// BYSETPOS (ADR-0010, ADR-0027). Day counts are generous enough for
    /// every supported RSCALE calendar (months of at most 31 days, years
    /// of at most 390 days).
    pub(crate) fn max_period_candidates(&self) -> u64 {
        let s = &self.spec;
        let n = |v: usize| v.max(1) as u64;
        let secs = n(s.seconds.len());
        let mins = n(s.minutes.len());
        let hours = n(s.hours.len());
        match s.freq {
            Freq::Secondly => 1,
            Freq::Minutely => secs,
            Freq::Hourly => mins * secs,
            Freq::Daily => hours * mins * secs,
            Freq::Weekly => 7 * hours * mins * secs,
            Freq::Monthly => 31 * hours * mins * secs,
            Freq::Yearly => 390 * hours * mins * secs,
        }
    }

    /// True when no BYSETPOS value can select anything in any period, so
    /// the rule contributes nothing beyond DTSTART (ADR-0010). Found by
    /// fuzzing: FREQ=MINUTELY;BYDAY=TU;BYSETPOS=3 otherwise walks the full
    /// 400 x INTERVAL empty span one hour at a time.
    pub(crate) fn set_pos_unreachable(&self) -> bool {
        // End state, build step 4: a rule that matches no second at all
        // ends the same way.
        if self.spec.never {
            return true;
        }
        let max = self.max_period_candidates();
        !self.spec.by_set_pos.is_empty()
            && self
                .spec
                .by_set_pos
                .iter()
                .all(|&p| u64::from(p.unsigned_abs()) > max)
    }

    /// True when a sub-daily rule provably yields nothing beyond DTSTART
    /// (ADR-0010). Sub-daily periods step the civil wall clock (ADR-0007),
    /// so period `k` starts at unit `u0 + k x INTERVAL`.
    ///
    /// 1. Time of day: the period start's unit of the day takes exactly
    ///    the values `u0 mod g + j x g`, `g = gcd(INTERVAL, D)` (`D` = units
    ///    per day), all of them within one `time_of_day_cycle`. If none
    ///    passes BYHOUR/BYMINUTE/BYSECOND, the rule is empty whatever its
    ///    day-level parts, since those can only remove candidates.
    /// 2. Joint with the day-level parts (Gregorian only): see the comment
    ///    in the body.
    ///
    /// Found in review: FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15
    /// from an even second walked the whole 400 x INTERVAL limit; the
    /// time-budget sweep (`tests/slow_rules.rs`) then found the joint case,
    /// e.g. FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR,
    /// where each time of day falls on only one weekday.
    ///
    /// Metered (end state, build step 3b; SECURITY.md): every time of day
    /// and every day the analysis examines is one step of the plan's meter,
    /// so a joint analysis (up to one day's units plus 146,097 days) is
    /// charged to the call's `step_budget`. When the budget runs out the
    /// analysis stops and answers `true`, so the cursor ends at once and the
    /// call that owns the meter reports `StepBudgetExceeded`.
    pub(crate) fn sub_daily_unreachable(&self) -> bool {
        let s = &self.spec;
        let Some((unit, per_day)) = sub_daily_unit(s.freq) else {
            return false;
        };
        let interval = s.interval;
        let u0 = s.start.civil_seconds().div_euclid(unit);
        // Residues of the period start modulo one day: u0 + j x gcd(I, D).
        let g = gcd(interval.rem_euclid(per_day), per_day);
        let mut r = u0.rem_euclid(per_day) % g;
        let mut any_time = false;
        let mut steps = Charge::new(&self.meter);
        while r < per_day {
            if !steps.step() {
                return true;
            }
            if self.time_of_day_passes(r * unit) {
                any_time = true;
                break;
            }
            r += g;
        }
        if !steps.flush() || !any_time {
            return true;
        }
        // ADR-0063 (B6): an RSCALE calendar's day parts do not repeat every
        // 146097 days, but the weekday does (146097 = 7 x 20871), and the
        // other day parts can only remove candidates. So for RSCALE rules the
        // joint analysis runs on BYDAY alone: a rule whose reachable times
        // never fall on a BYDAY weekday is empty in every calendar. The pre-0.1.0 code
        // walked such a rule period by period to the range end.
        let weekday_only = !s.cal.is_native_gregorian();
        if !self.has_day_parts() || (weekday_only && s.by_day.is_empty()) {
            return false;
        }
        // Joint analysis with the day-level parts. Gregorian dates, and
        // with them every day-level part, repeat every 146097 days, so the
        // calendar repeats every C = 146097 x D units. Reachable period
        // starts are the units u = u0 (mod g), g = gcd(I, C). A start on day
        // z at unit-of-day t means u = z x D + t, so for each time t that
        // passes the time filters (and is reachable modulo a = gcd(g, D)),
        // z must satisfy (D/a) z = (u0 - t)/a (mod m), m = g/a. D/a and m
        // are coprime and m divides 146097, so z falls in one residue class
        // modulo m. The rule is empty unless some day of one full cycle
        // passes the day parts and lies in one of those classes.
        let cycle_units = (DAYS_PER_CYCLE as i128) * per_day as i128;
        let g = gcd128(interval as i128 % cycle_units, cycle_units) as i64;
        let a = gcd(g, per_day);
        let m = g / a;
        let step = (per_day / a).rem_euclid(m.max(1));
        let inv = if m > 1 { mod_inverse(step, m) } else { 0 };
        let mut classes = vec![false; m.max(1) as usize];
        let mut n_classes = 0usize;
        // Only the times with u0 - t divisible by a can be reached, so the
        // walk visits those alone (build step 3b; the others were skipped
        // by a remainder test inside the loop before).
        for t in (u0.rem_euclid(a)..per_day).step_by(a as usize) {
            if !steps.step() {
                return true;
            }
            let diff = u0 - t;
            if !self.time_of_day_passes(t * unit) {
                continue;
            }
            let c = if m > 1 {
                ((diff / a).rem_euclid(m) as i128 * inv as i128).rem_euclid(m as i128) as usize
            } else {
                0
            };
            if !classes[c] {
                classes[c] = true;
                n_classes += 1;
                if n_classes == classes.len() {
                    break;
                }
            }
        }
        let z0 = s.start.date.days();
        for z in z0..z0 + DAYS_PER_CYCLE {
            if !steps.step() {
                return true;
            }
            let day_ok = if weekday_only {
                let wd = crate::civil::Weekday::from_index(z + 3);
                s.by_day.iter().any(|e| e.weekday == wd)
            } else {
                s.sub_daily_day_passes(z) != Ok(false)
            };
            if classes[z.rem_euclid(m.max(1)) as usize] && day_ok {
                // A spent budget wins over the answer: the cursor stops.
                return !steps.flush();
            }
        }
        steps.flush();
        true
    }

    /// Whether a period starting at `sod` seconds after midnight passes
    /// BYHOUR/BYMINUTE/BYSECOND. Parts finer than FREQ expand inside the
    /// period instead of filtering it, so only coarser parts are checked.
    fn time_of_day_passes(&self, sod: i64) -> bool {
        let s = &self.spec;
        let ok = |list: &[u8], v: i64| list.is_empty() || list.contains(&(v as u8));
        let (h, m, sec) = (sod / 3600, (sod / 60) % 60, sod % 60);
        ok(&s.hours, h)
            && (s.freq > Freq::Minutely || ok(&s.minutes, m))
            && (s.freq > Freq::Secondly || ok(&s.seconds, sec))
    }

    fn has_day_parts(&self) -> bool {
        let s = &self.spec;
        !(s.by_month.is_empty()
            && s.by_week_no.is_empty()
            && s.by_year_day.is_empty()
            && s.by_month_day.is_empty()
            && s.by_day.is_empty())
    }

    /// Turn a rule-generated civil candidate into an occurrence. Returns
    /// `None` when the candidate is in a DST gap and the policy is Skip
    /// (ADR-0005).
    pub fn materialize(&self, c: DateTime) -> Result<Option<Occurrence>, Error> {
        Ok(Some(match &self.kind {
            Kind::Date => Occurrence::Date(c.date),
            Kind::Floating => Occurrence::Floating(c),
            Kind::Utc => Occurrence::Utc(c),
            Kind::Zoned(z) => {
                let r = tz::resolve(c, z)?;
                if r.transition == Transition::Gap && self.gap == GapPolicy::Skip {
                    return Ok(None);
                }
                Occurrence::Zoned(r.zoned)
            }
        }))
    }

    /// Upper bound on the key of any occurrence generated from a civil time
    /// at or before `civil_seconds` (ADR-0036).
    pub fn key_ceiling(&self, civil_seconds: i64) -> i64 {
        match &self.kind {
            Kind::Zoned(tz) => tz::key_ceiling(tz, civil_seconds),
            _ => civil_seconds,
        }
    }

    /// Civil-time window that can contain every candidate whose key lies in
    /// `[lo, hi]` (ADR-0036).
    pub fn civil_window(&self, lo: i64, hi: i64) -> (i64, i64) {
        match &self.kind {
            Kind::Zoned(tz) => (tz::civil_floor(tz, lo), tz::civil_ceiling(tz, hi)),
            _ => (lo, hi),
        }
    }
}

/// RFC 7529 §4 item 1: numeric ranges are defined by the RSCALE calendar
/// (ADR-0033). Without RSCALE the RFC 5545 ranges were already checked by
/// the parser.
fn check_calendar_ranges(rule: &Rule, cal: &dyn Calendar) -> Result<(), Error> {
    if !rule.by_week_no.is_empty() && !cal.is_native_gregorian() {
        return Err(Error::unsupported(format!(
            "BYWEEKNO with RSCALE={}: week numbering is only defined for the Gregorian \
             calendar (ADR-0033)",
            cal.cldr_name()
        )));
    }
    for m in &rule.by_month {
        let ok =
            m.num >= 1 && m.num <= cal.max_month() && (!m.leap || cal.leap_month_possible(m.num));
        if !ok {
            return Err(Error::rule(format!(
                "BYMONTH={m} is not a month of the {} calendar",
                cal.cldr_name()
            )));
        }
    }
    let md = cal.max_days_in_month() as i16;
    if rule.by_month_day.iter().any(|n| n.abs() > md) {
        return Err(Error::rule(format!(
            "BYMONTHDAY out of range for {}",
            cal.cldr_name()
        )));
    }
    let yd = cal.max_days_in_year() as i16;
    if rule.by_year_day.iter().any(|n| n.abs() > yd) {
        return Err(Error::rule(format!(
            "BYYEARDAY out of range for {}",
            cal.cldr_name()
        )));
    }
    // ADR-0029 (amended): a BYSETPOS value out of range is reported as
    // BYSETPOS, not as BYYEARDAY. The parser already bounds it at 999.
    if rule.by_set_pos.iter().any(|n| n.abs() > 999) {
        return Err(Error::rule(format!(
            "BYSETPOS out of range for {}",
            cal.cldr_name()
        )));
    }
    Ok(())
}

/// Days in one 400-year Gregorian cycle.
const DAYS_PER_CYCLE: i64 = 146_097;

/// Batched metering for a loop (end state, build step 3b): one step per
/// iteration, charged to the meter every [`Charge::BATCH`] iterations and
/// at [`Charge::flush`].
struct Charge<'a> {
    meter: &'a crate::steps::Meter,
    pending: u64,
}

impl<'a> Charge<'a> {
    const BATCH: u64 = 1024;

    fn new(meter: &'a crate::steps::Meter) -> Charge<'a> {
        Charge { meter, pending: 0 }
    }

    /// Count one iteration. `false` once the budget is spent.
    fn step(&mut self) -> bool {
        self.pending += 1;
        if self.pending >= Self::BATCH {
            self.flush()
        } else {
            true
        }
    }

    /// Charge the iterations not charged yet. `false` once the budget is
    /// spent.
    fn flush(&mut self) -> bool {
        let k = core::mem::take(&mut self.pending);
        self.meter.charge(k)
    }
}

/// Seconds per FREQ unit and units per day, for sub-daily frequencies.
fn sub_daily_unit(freq: Freq) -> Option<(i64, i64)> {
    match freq {
        Freq::Secondly => Some((1, 86_400)),
        Freq::Minutely => Some((60, 1_440)),
        Freq::Hourly => Some((3600, 24)),
        _ => None,
    }
}

const fn gcd128(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Inverse of `x` modulo `m` (`gcd(x, m) = 1`, `m > 1`).
fn mod_inverse(x: i64, m: i64) -> i64 {
    let (mut old_r, mut r) = (x as i128, m as i128);
    let (mut old_s, mut s) = (1i128, 0i128);
    while r != 0 {
        let q = old_r / r;
        (old_r, r) = (r, old_r - q * r);
        (old_s, s) = (s, old_s - q * s);
    }
    debug_assert_eq!(old_r, 1);
    old_s.rem_euclid(m as i128) as i64
}

/// Greatest common divisor, with `gcd(0, n) = n`.
const fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}
