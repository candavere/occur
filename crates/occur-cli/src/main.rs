// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `occur`: expand an iCalendar recurrence set from the command line.
//!
//! The common case (A-PD 3) is `occur next "<RRULE>" --start <DTSTART>`,
//! which prints the first 10 instances (`--count N` for another number).
//! `--help` lists only the common options; `--help-all` lists every one.
//!
//! Input is content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE
//! blocks) from `--file`, standard input, positional arguments, or the
//! `--dtstart` / `--rrule` / `--rdate` / `--exdate` options. Output is one instance per line,
//! written as each instance is produced (ADR-0052): a failure after some
//! instances leaves those on standard output and reports the error on
//! standard error. Reaching the end of the supported range is not an
//! error; it is reported on standard error after the instances, with
//! exit status 0.
//!
//! Exit status: 0 success; 1 `--nth` found no such instance; 2 an error
//! in the input or the options; 3 the step budget ran out before the
//! answer (ADR-0063; raise it with `--step-budget`); 4 an internal error.

use occur::__internal::Strategy;
use occur::Occurrence;
use occur::builder::Rule;
use occur::options::{Compat, MultipleRrules, Options, UnknownProperties};
use occur::query::{EndReason, Nth};
use occur::sets::{Kind, parse_dtstart};
use occur::sets::{Override, Range, RecurrenceSet, Stamp};
use occur::spec::codec::{jcal, jscal, xcal};
use occur::tz::GapPolicy;
use std::io::{BufWriter, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::Arc;

/// `occur --help` (A-PD 3): the common invocation and its flags only.
/// Every other option is in [`USAGE`], printed by `--help-all`.
const SHORT_USAGE: &str = "usage: occur next \"<RRULE>\" --start <DTSTART> [--count N]

examples:
  occur next 'FREQ=WEEKLY;BYDAY=MO,WE' --start 20260105T090000
  occur next 'FREQ=DAILY' --start TZID=Europe/Berlin:20260105T090000 --count 3

options:
  --start DTSTART        the first instance (required, no default):
                         20260105T090000 (floating), 20260105T090000Z (UTC),
                         TZID=Europe/Berlin:20260105T090000 or VALUE=DATE:20260105
  --count N              how many instances to print (default 10)
  --json                 one JSON object per instance
  -h, --help             this help
  --help-all             every option (RDATE, EXDATE, windows, nth, reverse,
                         codecs, step budget, ...)
  --version              the version and the bundled tzdb version
";

/// The default `--count` of `occur next` (A-PD 3).
const NEXT_DEFAULT_COUNT: usize = 10;

/// `occur --help-all`: every option (before A-PD this was `--help`).
const USAGE: &str = "usage: occur next \"<RRULE>\" --start <DTSTART> [--count N] [OPTIONS]
       occur [INPUT] [MODE] [OPTIONS]

next (the common case):
  RRULE                  one RRULE value, e.g. 'FREQ=DAILY;COUNT=5'
  --start DTSTART        the first instance (required, no default)
  --count N              how many instances (default 10); the options below
                         (--json, --gap, --exdate, ...) work with next too

input (content lines; default: standard input):
  LINE ...               content lines as arguments, e.g. 'RRULE:FREQ=DAILY'
  --file PATH            read content lines from PATH
  --dtstart VALUE        e.g. 'TZID=America/New_York:20250307T023000'
  --rrule VALUE          e.g. 'FREQ=DAILY;COUNT=5' (repeatable with --union)
  --rdate VALUE          e.g. '20250310T090000' (repeatable)
  --exdate VALUE         (repeatable)
  --override RID=START[;THISANDFUTURE]
                         reschedule an instance (RECURRENCE-ID values)

mode (default: list):
  --between START END    instances in [START, END)
  --contains T           print true/false
  --nth N                the Nth instance (0-based)
  --rev                  descending order (bounded sets; with --before T any set)
  --before T             with --rev: instances before T
  --text                 describe each RRULE in English (needs no DTSTART)
  --to-jcal RRULE | --from-jcal JSON | --to-xcal RRULE | --from-xcal XML
  --to-jscal RRULE | --from-jscal JSON   RFC 8984 RecurrenceRule objects
                         (--to-jscal: put a DTSTART line first to write a
                         UTC UNTIL in DTSTART's zone)

options:
  --limit N              at most N instances (default 20; 0 = no limit); a
                         finite set cut short is noted on stderr; --between
                         stops collecting there too
  --json                 one JSON object per instance (NDJSON): start,
                         recurrence_id, value_type, tzid, utc_offset_seconds, key
  --ignore-unknown       skip properties other than DTSTART, RRULE, RDATE,
                         EXDATE and VTIMEZONE (default: reject them)
  --strategy cursor|oracle   (oracle needs --horizon)
  --horizon DATETIME     last civil time the oracle visits (e.g. 20300101T000000)
  --gap shift|skip       DST-gap policy (default shift, RFC 5545 erratum 4271)
  --union                allow several RRULEs (their union; not RFC 5545)
  --compat NAME          compatibility preset: strict (default), libical,
                         dateutil, rust-rrule, rrule-js, shipmonk, rfc8984;
                         --gap and --union still apply on top
  --step-budget N        most periods one query may visit (default 2000000)
  --version              print the version and the bundled tzdb version

exit status: 0 success (including a set that ends at the supported range,
noted on stderr); 1 --nth found no such instance; 2 usage or parse error;
3 step budget exceeded (raise it with --step-budget); 4 internal error
(before 0.1.0, exit 3 meant an internal error)
";

/// Set when a library call stopped at the step budget (ADR-0063), so that
/// `main` exits with status 3 rather than 2.
static BUDGET_EXCEEDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A library error as the message `run` reports.
fn lib(e: occur::Error) -> String {
    if matches!(e, occur::Error::StepBudgetExceeded { .. }) {
        BUDGET_EXCEEDED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    e.to_string()
}

/// How `run` ended without an I/O-level failure.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    /// `--nth` has no such instance (exit 1).
    NotFound,
}

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = BufWriter::new(stdout.lock());
    let mut err = stderr.lock();
    // The FFI-style catch is a last line of defence only; values already
    // produced are flushed before the error is reported (ADR-0052).
    let r = catch_unwind(AssertUnwindSafe(|| run(args, &mut out, &mut err)));
    let flushed = out.flush();
    let code = match r {
        Ok(Ok(Outcome::Done)) => ExitCode::SUCCESS,
        Ok(Ok(Outcome::NotFound)) => ExitCode::from(1),
        Ok(Err(e)) => {
            let _ = writeln!(err, "occur: {e}");
            if BUDGET_EXCEEDED.load(std::sync::atomic::Ordering::Relaxed) {
                ExitCode::from(3)
            } else {
                ExitCode::from(2)
            }
        }
        Err(_) => {
            let _ = writeln!(err, "occur: internal error (please report it)");
            ExitCode::from(4)
        }
    };
    if let Err(e) = flushed {
        let _ = writeln!(err, "occur: {e}");
        return ExitCode::from(2);
    }
    code
}

/// The stderr note for a set that ended at the supported range.
fn range_note(set: &RecurrenceSet) -> String {
    // ADR-0059: an RSCALE calendar can end before 9999-12-31 (Hebrew in 6239,
    // Ethiopic Amete Alem in 4507, Buddhist in 9456); the note names the
    // range end the set actually has.
    if let Ok(Some(day)) = set.calendar_range_end() {
        let limit = match set.dtstart().kind() {
            Kind::Date => day.to_string(),
            Kind::Zoned(_) => format!("{day}, the last day the RRULE's calendar supports"),
            _ => format!("{day}T23:59:59"),
        };
        return format!("stopped at the end of the supported range ({limit})");
    }
    let limit = match set.dtstart().kind() {
        Kind::Zoned(_) => "9999-12-30T22:00:00Z, the last supported instant",
        Kind::Date => "9999-12-31",
        _ => "9999-12-31T23:59:59",
    };
    format!("stopped at the end of the supported range ({limit})")
}

fn stamp(s: &str, set: &RecurrenceSet) -> Result<Stamp, String> {
    // Accept `TZID=..:value`, `VALUE=DATE:value` or a bare value, parsed
    // like a DTSTART, then checked by the set against its kind.
    let _ = set;
    parse_dtstart(s).map_err(|e| e.to_string())
}

/// `occur next RRULE --start DTSTART [--count N] [OPTIONS]` (A-PD 3) as
/// the equivalent `--dtstart`, `--rrule` and `--limit` arguments, so it
/// shares one code path with every other mode. `None` when `args` is not a
/// `next` invocation.
fn next_args(args: &[String]) -> Option<Result<Vec<String>, String>> {
    if args.first().map(String::as_str) != Some("next") {
        return None;
    }
    let mut rule = None;
    let mut start = None;
    let mut count = NEXT_DEFAULT_COUNT;
    let mut rest = Vec::new();
    let mut it = args[1..].iter();
    let need = |it: &mut std::slice::Iter<String>, f: &str| {
        it.next()
            .cloned()
            .ok_or_else(|| format!("{f} needs a value\n\n{SHORT_USAGE}"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--start" => match need(&mut it, a) {
                Ok(v) => start = Some(v),
                Err(e) => return Some(Err(e)),
            },
            "--count" | "-n" => match need(&mut it, a).and_then(|v| {
                v.parse::<usize>()
                    .ok()
                    .filter(|n| *n >= 1)
                    .ok_or_else(|| "--count needs a positive number".to_string())
            }) {
                Ok(n) => count = n,
                Err(e) => return Some(Err(e)),
            },
            "-h" | "--help" | "--help-all" => return Some(Ok(vec![a.clone()])),
            r if !r.starts_with('-') && rule.is_none() => rule = Some(r.to_string()),
            r if !r.starts_with('-') => {
                return Some(Err(format!(
                    "occur next takes one RRULE; '{r}' is a second one\n\n{SHORT_USAGE}"
                )));
            }
            _ => {
                // An option for the general parser, with its values.
                rest.push(a.clone());
                let values = match a.as_str() {
                    "--between" => 2,
                    "--dtstart" | "--rrule" | "--limit" => {
                        return Some(Err(format!(
                            "{a} does not go with occur next; use the RRULE argument, --start and --count"
                        )));
                    }
                    "--rdate" | "--exdate" | "--override" | "--gap" | "--compat"
                    | "--step-budget" | "--before" | "--horizon" | "--strategy" | "--file"
                    | "--contains" | "--nth" => 1,
                    _ => 0,
                };
                for _ in 0..values {
                    match need(&mut it, a) {
                        Ok(v) => rest.push(v),
                        Err(e) => return Some(Err(e)),
                    }
                }
            }
        }
    }
    let Some(rule) = rule else {
        return Some(Err(format!(
            "occur next needs an RRULE, e.g. 'FREQ=DAILY'\n\n{SHORT_USAGE}"
        )));
    };
    let Some(start) = start else {
        return Some(Err(format!(
            "occur next needs --start DTSTART (the first instance; there is no default)\n\n{SHORT_USAGE}"
        )));
    };
    // `--rrule` and `--dtstart` add the property name themselves.
    let rule = match rule.get(..6) {
        Some(p) if p.eq_ignore_ascii_case("RRULE:") => rule[6..].to_string(),
        _ => rule,
    };
    let start = match start.get(..8) {
        Some(p) if p.eq_ignore_ascii_case("DTSTART:") || p.eq_ignore_ascii_case("DTSTART;") => {
            start[8..].to_string()
        }
        _ => start,
    };
    let mut v = vec![
        "--dtstart".to_string(),
        start,
        "--rrule".to_string(),
        rule,
        "--limit".to_string(),
        count.to_string(),
    ];
    v.extend(rest);
    Some(Ok(v))
}

fn run(args: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) -> Result<Outcome, String> {
    let io = |e: std::io::Error| e.to_string();
    // `occur next` prints exactly --count instances; the "--limit cut the
    // set short" note does not apply to it.
    let (args, next_mode) = match next_args(&args) {
        Some(r) => (r?, true),
        None => (args, false),
    };
    let mut lines: Vec<String> = Vec::new();
    let mut file = None;
    let mut mode = "list".to_string();
    let mut mode_args: Vec<String> = Vec::new();
    let mut limit = 20usize;
    let mut strategy = Strategy::Cursor;
    let mut horizon = None;
    let mut gap = None;
    let mut union = false;
    let mut compat = Compat::strict();
    let mut before = None;
    let mut overrides = Vec::new();
    let mut step_budget = occur::options::DEFAULT_STEP_BUDGET;
    let mut json = false;
    let mut ignore_unknown = false;
    let mut it = args.into_iter();
    let need = |it: &mut std::vec::IntoIter<String>, f: &str| {
        it.next()
            .ok_or_else(|| format!("{f} needs a value\n\n{SHORT_USAGE}"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                out.write_all(SHORT_USAGE.as_bytes()).map_err(io)?;
                return Ok(Outcome::Done);
            }
            "--help-all" => {
                out.write_all(USAGE.as_bytes()).map_err(io)?;
                return Ok(Outcome::Done);
            }
            "--version" => {
                writeln!(
                    out,
                    "occur {} (tzdb {})",
                    env!("CARGO_PKG_VERSION"),
                    occur::tz::tzdb_version()
                )
                .map_err(io)?;
                return Ok(Outcome::Done);
            }
            "--file" => file = Some(need(&mut it, &a)?),
            "--dtstart" => lines.push(format!("DTSTART{}", prefix(&need(&mut it, &a)?))),
            "--rrule" => lines.push(format!("RRULE:{}", need(&mut it, &a)?)),
            "--rdate" => lines.push(format!("RDATE{}", prefix(&need(&mut it, &a)?))),
            "--exdate" => lines.push(format!("EXDATE{}", prefix(&need(&mut it, &a)?))),
            "--override" => overrides.push(need(&mut it, &a)?),
            "--between" => {
                mode = a.clone();
                mode_args = vec![need(&mut it, &a)?, need(&mut it, &a)?];
            }
            "--contains" | "--nth" | "--to-jcal" | "--from-jcal" | "--to-xcal" | "--from-xcal"
            | "--to-jscal" | "--from-jscal" => {
                mode = a.clone();
                mode_args = vec![need(&mut it, &a)?];
            }
            "--rev" | "--text" => mode = a.clone(),
            "--json" => json = true,
            "--ignore-unknown" => ignore_unknown = true,
            "--before" => before = Some(need(&mut it, &a)?),
            "--limit" => {
                limit = need(&mut it, &a)?
                    .parse()
                    .map_err(|_| "--limit needs a number")?
            }
            "--strategy" => {
                strategy = match need(&mut it, &a)?.as_str() {
                    "cursor" => Strategy::Cursor,
                    "oracle" => Strategy::Oracle,
                    s => return Err(format!("unknown strategy '{s}'")),
                }
            }
            "--horizon" => horizon = Some(need(&mut it, &a)?),
            "--gap" => {
                gap = Some(match need(&mut it, &a)?.as_str() {
                    "shift" => GapPolicy::Shift,
                    "skip" => GapPolicy::Skip,
                    s => return Err(format!("unknown gap policy '{s}'")),
                })
            }
            "--compat" => {
                let n = need(&mut it, &a)?;
                compat = Compat::from_name(&n).ok_or_else(|| {
                    format!(
                        "unknown compat preset '{n}' (one of {})",
                        Compat::NAMES.join(", ")
                    )
                })?;
            }
            "--union" => union = true,
            "--step-budget" => {
                step_budget = need(&mut it, &a)?
                    .parse()
                    .map_err(|_| "--step-budget needs a number")?
            }
            // A positional argument is a content line.
            line if !line.starts_with('-') => lines.push(line.to_string()),
            other => return Err(format!("unknown argument '{other}'\n\n{SHORT_USAGE}")),
        }
    }
    // Codec modes need no recurrence set.
    // INVARIANT: every mode that reads `mode_args[i]` set exactly that many
    // values when it was parsed above.
    let codec = match mode.as_str() {
        "--to-jcal" => Some(jcal::to_jcal(&mode_args[0])),
        "--from-jcal" => Some(jcal::from_jcal(&mode_args[0])),
        "--to-xcal" => Some(xcal::to_xcal(&mode_args[0])),
        "--from-xcal" => Some(xcal::from_xcal(&mode_args[0])),
        "--to-jscal" => Some(jscal::to_jscal(&mode_args[0])),
        "--from-jscal" => Some(jscal::from_jscal(&mode_args[0])),
        _ => None,
    };
    if let Some(r) = codec {
        writeln!(out, "{}", r.map_err(|e| e.to_string())?).map_err(io)?;
        return Ok(Outcome::Done);
    }
    let mut text = lines.join("\n");
    if let Some(f) = file {
        text = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))? + "\n" + &text;
    } else if lines.is_empty() {
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
    }
    if mode == "--text" {
        return describe(&text, out);
    }
    // --compat first; --gap and --union then change only their own field.
    let mut opts = Options::default()
        .with_calendars(Arc::new(occur_icu::IcuCalendars::new()))
        .with_compat(compat);
    if let Some(g) = gap {
        opts = opts.with_gap(g);
    }
    if union {
        opts = opts.with_multiple_rrules(MultipleRrules::Union);
    }
    let opts = opts
        .with_step_budget(step_budget)
        .with_unknown_properties(if ignore_unknown {
            UnknownProperties::Ignore
        } else {
            UnknownProperties::Reject
        });
    let mut set = RecurrenceSet::parse_with(&text, &opts).map_err(lib)?;
    for o in overrides {
        let (rid, rest) = o.split_once('=').ok_or("--override needs RID=START")?;
        let (start, range) = match rest.split_once(';') {
            Some((s, r)) if r.eq_ignore_ascii_case("THISANDFUTURE") => (s, Range::ThisAndFuture),
            Some((_, r)) => return Err(format!("unknown override range '{r}'")),
            None => (rest, Range::ThisInstance),
        };
        let ov = Override::new(stamp(rid, &set)?, stamp(start, &set)?, range);
        set = set.with_override(ov).map_err(lib)?;
    }
    let lim = if limit == 0 { usize::MAX } else { limit };
    // A set is finite when every RRULE has COUNT or UNTIL (or there is
    // none); cutting one short at --limit is noted on stderr.
    let finite = set
        .rrules()
        .iter()
        .all(|r| r.count().is_some() || r.until().is_some());
    let truncated = |err: &mut dyn Write| {
        if next_mode {
            return Ok(());
        }
        writeln!(
            err,
            "occur: stopped at --limit {limit}; the set has more instances (--limit 0 prints all)"
        )
        .map_err(io)
    };
    // One instance: its start and RECURRENCE-ID (equal unless an override
    // moved it).
    let mut push = |start: &Occurrence, rid: &Occurrence| -> Result<(), String> {
        if json {
            writeln!(out, "{}", json_line(start, rid)).map_err(io)
        } else {
            writeln!(out, "{start}").map_err(io)
        }
    };
    match mode.as_str() {
        "list" => match strategy {
            Strategy::Oracle => {
                let h = horizon.ok_or("--strategy oracle needs --horizon")?;
                let h = match parse_dtstart(&h).map_err(|e| e.to_string())? {
                    Stamp::Floating(dt) | Stamp::Utc(dt) | Stamp::Zoned(dt, _) => dt,
                    Stamp::Date(d) => occur::civil::DateTime::midnight(d),
                    _ => return Err("--horizon: unsupported value".to_string()),
                };
                for o in set.expand(Strategy::Oracle, h, lim).map_err(lib)? {
                    push(&o, &o)?;
                }
            }
            // Strategy is #[non_exhaustive]; the cursor is the default.
            _ => {
                let mut it = set.instances().map_err(lib)?;
                for i in it.by_ref().take(lim) {
                    push(i.start(), i.recurrence_id())?;
                }
                if limit != 0 && finite && it.next().is_some() {
                    truncated(err)?;
                } else if it.end_reason() == Some(EndReason::RangeEnd) {
                    writeln!(err, "occur: {}", range_note(&set)).map_err(io)?;
                }
            }
        },
        "--between" => {
            let (a, b) = (stamp(&mode_args[0], &set)?, stamp(&mode_args[1], &set)?);
            // Build step 3b: collect at most one more than --limit, so the
            // walk stops there instead of collecting the whole window.
            let v = set
                .between_instances_limited(&a, &b, lim.saturating_add(1))
                .map_err(lib)?;
            for i in v.iter().take(lim) {
                push(i.start(), i.recurrence_id())?;
            }
            if v.len() > lim {
                truncated(err)?;
            }
        }
        "--contains" => {
            let t = stamp(&mode_args[0], &set)?;
            let c = set.contains(&t).map_err(lib)?;
            writeln!(out, "{c}").map_err(io)?;
        }
        "--nth" => {
            // B7: parsed as u64 and passed on unnarrowed.
            let n: u64 = mode_args[0].parse().map_err(|_| "--nth needs a number")?;
            match set.nth_or_end(n).map_err(lib)? {
                Nth::Instance(o) => match set.nth_instance(n).map_err(lib)? {
                    Some(i) if !set.overrides().is_empty() => push(i.start(), i.recurrence_id())?,
                    _ => push(&o, &o)?,
                },
                Nth::End(why) => {
                    let because = match why {
                        EndReason::RangeEnd => range_note(&set),
                        EndReason::Count => "COUNT ends it first".to_string(),
                        EndReason::Until => "UNTIL ends it first".to_string(),
                        EndReason::EmptySpan => "no later period can match".to_string(),
                        _ => "it has fewer instances".to_string(),
                    };
                    writeln!(err, "occur: the set has no instance {n}: {because}").map_err(io)?;
                    return Ok(Outcome::NotFound);
                }
                Nth::Beyond { bound } => {
                    writeln!(
                        err,
                        "occur: the set has no instance {n}: its COUNT allows at most {bound}"
                    )
                    .map_err(io)?;
                    return Ok(Outcome::NotFound);
                }
                _ => return Ok(Outcome::NotFound),
            }
        }
        "--rev" => {
            // Both forms are finite: `iter_rev` needs a bounded set, and
            // `--before` stops at DTSTART.
            let mut it = match before {
                Some(t) => set.instances_rev_from(&stamp(&t, &set)?),
                None => set.instances_rev(),
            }
            .map_err(lib)?;
            for i in it.by_ref().take(lim) {
                push(i.start(), i.recurrence_id())?;
            }
            if limit != 0 && it.next().is_some() {
                truncated(err)?;
            }
        }
        // INVARIANT: `mode` is only ever set to one of the arms above.
        _ => unreachable!(),
    }
    Ok(Outcome::Done)
}

/// `--text`: each RRULE in English, one per line ([`Rule::to_text`]). The
/// input needs no DTSTART; lines other than RRULE are not read.
fn describe(text: &str, out: &mut dyn Write) -> Result<Outcome, String> {
    let mut any = false;
    for line in text.lines() {
        let t = line.trim();
        let is_rrule = t
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("RRULE:") || p.eq_ignore_ascii_case("RRULE;"));
        if !is_rrule {
            continue;
        }
        let value = occur::__internal::ContentLine::parse(t)
            .map_err(|e| e.to_string())?
            .value;
        let rule = Rule::parse(&value).map_err(|e| e.to_string())?;
        writeln!(out, "{}", rule.to_text()).map_err(|e| e.to_string())?;
        any = true;
    }
    if !any {
        return Err("--text needs an RRULE".to_string());
    }
    Ok(Outcome::Done)
}

/// A JSON string literal.
fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// One `--json` line (NDJSON): the start and RECURRENCE-ID as the text
/// output prints them, the value type, the TZID of a zoned value, the UTC
/// offset in seconds (null for DATE and floating values), and the sort key
/// (`Occurrence::key`: Unix seconds for UTC and zoned values, civil seconds
/// since 1970 for DATE and floating values).
fn json_line(start: &Occurrence, rid: &Occurrence) -> String {
    let value_type = match start {
        Occurrence::Date(_) => "date",
        Occurrence::Floating(_) => "floating",
        Occurrence::Utc(_) => "utc",
        _ => "zoned",
    };
    let null_or = |v: Option<String>| v.unwrap_or_else(|| "null".to_string());
    format!(
        "{{\"start\":{},\"recurrence_id\":{},\"value_type\":\"{value_type}\",\"tzid\":{},\
         \"utc_offset_seconds\":{},\"key\":{}}}",
        json_str(&start.to_string()),
        json_str(&rid.to_string()),
        null_or(start.zone_name().map(json_str)),
        null_or(start.offset_seconds().map(|s| s.to_string())),
        start.key()
    )
}

/// `TZID=X:v` -> `;TZID=X:v`; `v` -> `:v`.
fn prefix(v: &str) -> String {
    if v.contains(':') {
        format!(";{v}")
    } else {
        format!(":{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, run};

    /// (outcome, stdout, stderr)
    fn full(args: &[&str]) -> (Result<Outcome, String>, String, String) {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let r = run(args.iter().map(|s| s.to_string()).collect(), &mut o, &mut e);
        (
            r,
            String::from_utf8(o).unwrap(),
            String::from_utf8(e).unwrap(),
        )
    }

    fn r(args: &[&str]) -> String {
        let (res, out, _) = full(args);
        assert_eq!(res, Ok(Outcome::Done));
        out
    }

    #[test]
    fn next_prints_ten_by_default_and_needs_a_start() {
        let out = r(&["next", "FREQ=DAILY", "--start", "20260105T090000"]);
        assert_eq!(out.lines().count(), 10);
        assert_eq!(out.lines().next(), Some("2026-01-05T09:00:00"));
        // The same as the long form, with --count, prefixes and --json.
        assert_eq!(
            r(&[
                "next",
                "RRULE:FREQ=DAILY",
                "--start",
                "DTSTART:20260105T090000",
                "-n",
                "3"
            ]),
            r(&[
                "--dtstart",
                "20260105T090000",
                "--rrule",
                "FREQ=DAILY",
                "--limit",
                "3"
            ])
        );
        let tz = r(&[
            "next",
            "FREQ=WEEKLY;BYDAY=MO",
            "--start",
            "TZID=Europe/Berlin:20260105T090000",
            "--count",
            "2",
            "--exdate",
            "TZID=Europe/Berlin:20260112T090000",
        ]);
        assert_eq!(tz.lines().count(), 2);
        // A finite rule cut short by --count prints no --limit note.
        let (res, out, err) = full(&[
            "next",
            "FREQ=DAILY;COUNT=5",
            "--start",
            "20260105T090000",
            "--count",
            "2",
        ]);
        assert_eq!(res, Ok(Outcome::Done));
        assert_eq!(out.lines().count(), 2);
        assert_eq!(err, "");
        // No default start, and the error says so.
        let (res, _, _) = full(&["next", "FREQ=DAILY"]);
        let e = res.unwrap_err();
        assert!(e.starts_with("occur next needs --start DTSTART"), "{e}");
        assert!(full(&["next", "--start", "20260105T090000"]).0.is_err());
        assert!(
            full(&[
                "next",
                "FREQ=DAILY",
                "--start",
                "20260105T090000",
                "--count",
                "0"
            ])
            .0
            .is_err()
        );
    }

    #[test]
    fn help_shows_common_flags_and_help_all_shows_the_rest() {
        let short = r(&["--help"]);
        assert!(short.starts_with("usage: occur next"));
        assert!(
            short.contains("--start") && short.contains("--count") && short.contains("--help-all")
        );
        assert!(!short.contains("--between") && !short.contains("--strategy"));
        assert_eq!(r(&["next", "--help"]), short);
        let all = r(&["--help-all"]);
        for flag in [
            "--between",
            "--nth",
            "--rev",
            "--strategy",
            "--step-budget",
            "--union",
            "--start",
        ] {
            assert!(all.contains(flag), "{flag}");
        }
        assert!(short.lines().count() <= 20, "{}", short.lines().count());
    }

    #[test]
    fn range_end_is_noted_on_stderr_and_is_not_an_error() {
        // ADR-0052: all instances that fit, then a note; exit status 0.
        let (res, out, err) = full(&["--dtstart", "99991230T090000", "--rrule", "FREQ=DAILY"]);
        assert_eq!(res, Ok(Outcome::Done));
        assert_eq!(out, "9999-12-30T09:00:00\n9999-12-31T09:00:00\n");
        assert_eq!(
            err,
            "occur: stopped at the end of the supported range (9999-12-31T23:59:59)\n"
        );
        // A limit that cuts the list first prints no note.
        let (_, _, err) = full(&[
            "--dtstart",
            "99991230T090000",
            "--rrule",
            "FREQ=DAILY",
            "--limit",
            "1",
        ]);
        assert_eq!(err, "");
        // COUNT met inside the range is not a range end.
        let (_, _, err) = full(&[
            "--dtstart",
            "99991230T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=2",
        ]);
        assert_eq!(err, "");
    }

    #[test]
    fn nth_past_the_range_says_so() {
        let (res, out, err) = full(&[
            "--dtstart",
            "20260101T090000",
            "--rrule",
            "FREQ=YEARLY",
            "--nth",
            "7974",
        ]);
        // Instances 0..=7973 are 2026..=9999.
        assert_eq!(
            r(&[
                "--dtstart",
                "20260101T090000",
                "--rrule",
                "FREQ=YEARLY",
                "--nth",
                "7973"
            ]),
            "9999-01-01T09:00:00\n"
        );
        assert_eq!(res, Ok(Outcome::NotFound));
        assert_eq!(out, "");
        assert_eq!(
            err,
            "occur: the set has no instance 7974: stopped at the end of the supported range \
             (9999-12-31T23:59:59)\n"
        );
        let (res, _, err) = full(&[
            "--dtstart",
            "20260101T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=2",
            "--nth",
            "5",
        ]);
        assert_eq!(res, Ok(Outcome::NotFound));
        assert!(err.ends_with("COUNT ends it first\n"), "{err}");
    }

    /// S1: the range note names the calendar's own range end. Before the
    /// fix every note said 9999-12-31.
    #[test]
    fn range_note_uses_the_calendars_range_end() {
        for (dtstart, rule, limit) in [
            (
                "VALUE=DATE:20260101",
                "RSCALE=HEBREW;FREQ=YEARLY",
                "6239-09-25",
            ),
            (
                "VALUE=DATE:20260101",
                "RSCALE=ETHIOAA;FREQ=YEARLY",
                "4507-09-30",
            ),
            (
                "20260101T090000",
                "RSCALE=BUDDHIST;FREQ=YEARLY",
                "9456-12-31T23:59:59",
            ),
            (
                "VALUE=DATE:20260101",
                "RSCALE=GREGORIAN;FREQ=YEARLY",
                "9999-12-31",
            ),
        ] {
            let (res, _, err) = full(&["--dtstart", dtstart, "--rrule", rule, "--limit", "0"]);
            assert_eq!(res, Ok(Outcome::Done), "{rule}");
            assert_eq!(
                err,
                format!("occur: stopped at the end of the supported range ({limit})\n"),
                "{rule}"
            );
        }
    }

    /// F2: huge --nth values report the range end (exit 1); before the fix
    /// the first panicked and the second printed year -1935656659.
    #[test]
    fn huge_nth_is_not_found() {
        for (rule, n) in [
            ("FREQ=WEEKLY;BYDAY=MO,WE", "18446744073709551614"),
            ("FREQ=DAILY", "5567833553318"),
            ("FREQ=SECONDLY", "9223372036854775808"),
        ] {
            let (res, out, err) =
                full(&["--dtstart", "20260101T090000", "--rrule", rule, "--nth", n]);
            assert_eq!(res, Ok(Outcome::NotFound), "{rule}");
            assert_eq!(out, "");
            assert_eq!(
                err,
                format!(
                    "occur: the set has no instance {n}: stopped at the end of the supported \
                     range (9999-12-31T23:59:59)\n"
                )
            );
        }
    }

    #[test]
    fn version_names_the_tzdb() {
        let v = r(&["--version"]);
        assert!(
            v.contains(&format!("tzdb {}", occur::tz::tzdb_version())),
            "{v}"
        );
    }

    #[test]
    fn list_both_strategies() {
        let base = [
            "--dtstart",
            "TZID=America/New_York:20250307T023000",
            "--rrule",
            "FREQ=DAILY;COUNT=5",
        ];
        let a = r(&base);
        let mut o = base.to_vec();
        o.extend(["--strategy", "oracle", "--horizon", "20250401T000000"]);
        assert_eq!(a, r(&o));
        assert_eq!(
            a.lines().nth(2),
            Some("2025-03-09T03:30:00-04:00[America/New_York]")
        );
    }

    #[test]
    fn modes() {
        let base = [
            "--dtstart",
            "20250101T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=5",
        ];
        let with = |extra: &[&str]| {
            let mut v = base.to_vec();
            v.extend_from_slice(extra);
            r(&v)
        };
        assert_eq!(with(&["--nth", "2"]), "2025-01-03T09:00:00\n");
        assert_eq!(with(&["--contains", "20250104T090000"]), "true\n");
        assert_eq!(
            with(&["--between", "20250102T000000", "20250104T000000"])
                .lines()
                .count(),
            2
        );
        assert_eq!(with(&["--rev"]).lines().next(), Some("2025-01-05T09:00:00"));
        assert_eq!(
            r(&["--to-jcal", "FREQ=YEARLY;BYMONTH=10"]),
            "{\"freq\":\"YEARLY\",\"bymonth\":10}\n"
        );
    }

    /// --json: one JSON object per instance, with the RECURRENCE-ID of a
    /// moved instance.
    #[test]
    fn json_lines() {
        let out = r(&[
            "--dtstart",
            "TZID=America/New_York:20250101T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=2",
            "--override",
            "20250102T140000Z=20250103T170000Z",
            "--json",
        ]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("{\"start\":\"2025-01-01T09:00:00-05:00[America/New_York]\""));
        assert!(lines[0].contains("\"value_type\":\"zoned\""));
        assert!(lines[0].contains("\"tzid\":\"America/New_York\""));
        assert!(lines[0].contains("\"utc_offset_seconds\":-18000"));
        assert!(lines[0].ends_with("\"key\":1735740000}"), "{}", lines[0]);
        // The RECURRENCE-ID as the override gave it (a UTC value here).
        assert!(lines[1].contains("\"recurrence_id\":\"2025-01-02T14:00:00Z\""));
        assert!(lines[1].contains("\"start\":\"2025-01-03T17:00:00Z\""));
        assert!(lines[1].contains("\"value_type\":\"utc\""));
        let floating = r(&[
            "--dtstart",
            "VALUE=DATE:20250101",
            "--rrule",
            "FREQ=DAILY;COUNT=1",
            "--json",
        ]);
        assert_eq!(
            floating,
            "{\"start\":\"2025-01-01\",\"recurrence_id\":\"2025-01-01\",\"value_type\":\"date\",\
             \"tzid\":null,\"utc_offset_seconds\":null,\"key\":1735689600}\n"
        );
    }

    /// --limit cutting a finite set short is noted on stderr; an unbounded
    /// set, or a limit that is not reached, is not.
    #[test]
    fn limit_notice_for_finite_sets() {
        let base = ["--dtstart", "20250101T090000", "--rrule"];
        let run_with = |rule: &str, extra: &[&str]| {
            let mut v = base.to_vec();
            v.push(rule);
            v.extend_from_slice(extra);
            full(&v)
        };
        let notice =
            "occur: stopped at --limit 2; the set has more instances (--limit 0 prints all)\n";
        let (res, out, err) = run_with("FREQ=DAILY;COUNT=5", &["--limit", "2"]);
        assert_eq!(res, Ok(Outcome::Done));
        assert_eq!(out.lines().count(), 2);
        assert_eq!(err, notice);
        assert_eq!(run_with("FREQ=DAILY;COUNT=2", &["--limit", "2"]).2, "");
        assert_eq!(run_with("FREQ=DAILY;COUNT=5", &["--limit", "0"]).2, "");
        assert_eq!(run_with("FREQ=DAILY", &["--limit", "2"]).2, "");
        assert_eq!(
            run_with(
                "FREQ=DAILY;UNTIL=20250110T090000",
                &["--limit", "2", "--rev"]
            )
            .2,
            notice
        );
        assert_eq!(
            run_with(
                "FREQ=DAILY",
                &[
                    "--limit",
                    "2",
                    "--between",
                    "20250101T000000",
                    "20250110T000000"
                ]
            )
            .2,
            notice
        );
        // The default limit of 20.
        let (_, out, err) = run_with("FREQ=DAILY;COUNT=21", &[]);
        assert_eq!(out.lines().count(), 20);
        assert!(err.starts_with("occur: stopped at --limit 20;"), "{err}");
    }

    #[test]
    fn text_mode_and_ignore_unknown() {
        assert_eq!(
            r(&[
                "--rrule",
                "FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=10",
                "--text"
            ]),
            "every 2 weeks on Tuesday and Thursday, 10 times\n"
        );
        let (res, _, _) = full(&["DTSTART:20250101T090000", "--text"]);
        assert!(res.is_err());
        let lines = [
            "DTSTART:20250101T090000",
            "SUMMARY:x",
            "RRULE:FREQ=DAILY;COUNT=2",
        ];
        let (res, _, _) = full(&lines);
        assert!(res.unwrap_err().contains("unsupported property 'SUMMARY'"));
        let mut v = lines.to_vec();
        v.push("--ignore-unknown");
        assert_eq!(r(&v), "2025-01-01T09:00:00\n2025-01-02T09:00:00\n");
    }

    #[test]
    fn rscale_through_icu() {
        let out = r(&[
            "--dtstart",
            "VALUE=DATE:20130210",
            "--rrule",
            "RSCALE=CHINESE;FREQ=YEARLY;COUNT=2",
        ]);
        assert_eq!(out, "2013-02-10\n2014-01-31\n");
    }
}
