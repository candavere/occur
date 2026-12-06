// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! C ABI for Occur (ADR-0041), experimental and unpublished. The header
//! `include/occur.h` is generated from this file by cbindgen
//! (`scripts/gen_c_header.sh`; `--check` fails when it is out of date).
//!
//! ABI version 4 (end state, build step 8). Every call goes through
//! `occur-bindings-core`, the layer the Python and JavaScript packages
//! use, so options, errors and the collection limit mean the same in C:
//!
//! - Layer 1 first: `occur_parse(rule, dtstart, opts, &set)`; DTSTART is
//!   required (Amendment A-PD 1 and 4). `occur_set_parse` reads content
//!   lines.
//! - Opaque handles with explicit ownership: `OccurOptions`, `OccurSet`
//!   and `OccurIter` are created by the library and freed by the caller
//!   with `occur_options_free`, `occur_set_free` and `occur_iter_free`;
//!   strings the library allocates are freed with `occur_string_free`.
//!   Every free function accepts NULL. The library never keeps a pointer
//!   it was given.
//! - Status codes: `OCCUR_SOME` (1) / `OCCUR_NONE` (0) or `OCCUR_OK` (0)
//!   on success, a negative `OCCUR_ERR_*` code on failure. After a
//!   failure the `occur_last_error_*` getters give the error's kind, a
//!   one-line message, and its details (Amendment A-PD 5).
//! - Results come back in caller-provided structs and arrays
//!   (`OccurInstance`, `occur_set_between`) or through iterator handles
//!   (`occur_iter_new`, `occur_set_iter_rev`).
//! - Collecting calls stop at the options' collection limit
//!   (`occur_default_collection_limit()` unless set) and report
//!   `OCCUR_ERR_LIMIT` instead of a silently short list.
//! - No Rust panic unwinds into C: every entry point catches panics and
//!   reports `OCCUR_ERR_PANIC` (a bug). Built with `panic = "abort"` the
//!   process aborts instead.
//!
//! Thread safety: an `OccurSet` may be read from several threads at once
//! (every call that takes `const OccurSet *`); `occur_set_add_override`
//! and `occur_set_free` need exclusive access. `OccurOptions` follows the
//! same rule (setters need exclusive access). An `OccurIter` may move
//! between threads but must not be used from two threads at once. The
//! last error is kept per thread.

use occur_bindings_core::{
    BindingError, BindingOptions, ErrorKind, Instance, NthOrEnd, RevValues, Set, Value, ValueKind,
    Values,
};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

// ---- constants ----------------------------------------------------------

/// The ABI version this header describes; `occur_abi_version()` returns
/// the version of the library actually linked.
pub const OCCUR_ABI_VERSION: u32 = 4;

/// An instance was produced (`occur_iter_next`, `occur_set_nth`,
/// `occur_set_after`, `occur_set_before`, `occur_set_contains`).
pub const OCCUR_SOME: c_int = 1;
/// Success with nothing to report: the iterator is finished, the set has
/// no n-th instance, or the key is not an instance.
pub const OCCUR_NONE: c_int = 0;
/// Success, for calls that have no "nothing" answer (`occur_parse`,
/// `occur_iter_new`, the option setters, ...). The same value as
/// `OCCUR_NONE`.
pub const OCCUR_OK: c_int = 0;
/// A required pointer argument was NULL. Nothing was consumed.
pub const OCCUR_ERR_NULL: c_int = -1;
/// The library rejected the input or the query: a malformed rule or
/// value, unsupported input, an unbounded reverse iteration, a value past
/// the supported range. `occur_last_error_kind()` names which.
pub const OCCUR_ERR_LIBRARY: c_int = -2;
/// A Rust panic was caught at the boundary (a bug; please report it).
pub const OCCUR_ERR_PANIC: c_int = -3;
/// The step budget was spent before the answer (ADR-0063); raise it with
/// `occur_options_set_step_budget`.
pub const OCCUR_ERR_BUDGET: c_int = -4;
/// A collecting call found more instances than the collection limit;
/// narrow the window or raise it with `occur_options_set_limit`.
pub const OCCUR_ERR_LIMIT: c_int = -5;
/// A bad argument: an unknown preset or gap policy name, or a string that
/// is not UTF-8.
pub const OCCUR_ERR_USAGE: c_int = -6;

/// `OccurInstance::kind`: an all-day `VALUE=DATE` value.
pub const OCCUR_DATE: c_int = 0;
/// `OccurInstance::kind`: a floating local time.
pub const OCCUR_FLOATING: c_int = 1;
/// `OccurInstance::kind`: a UTC time.
pub const OCCUR_UTC: c_int = 2;
/// `OccurInstance::kind`: a local time in a named zone.
pub const OCCUR_ZONED: c_int = 3;

/// End reasons (ADR-0057), as `occur_iter_end_reason` and
/// `occur_set_nth_or_end` report them. The iterator has not ended yet.
pub const OCCUR_END_NOT_YET: c_int = 0;
/// Every member was produced (no RRULE, or the end of a reverse
/// iteration).
pub const OCCUR_END_EXHAUSTED: c_int = 1;
/// COUNT was reached.
pub const OCCUR_END_COUNT: c_int = 2;
/// UNTIL was passed.
pub const OCCUR_END_UNTIL: c_int = 3;
/// The next member would lie past the end of the supported range.
pub const OCCUR_END_RANGE: c_int = 4;
/// No later period can produce an instance (proven for Gregorian rules).
pub const OCCUR_END_EMPTY_SPAN: c_int = 5;
/// Every RRULE has COUNT and the index is at or past the members COUNT
/// allows; the reason the set ends was not computed (ADR-0063).
pub const OCCUR_END_BEYOND_COUNT: c_int = 6;

// ---- types ----------------------------------------------------------------

/// Parse options (opaque). Create with `occur_options_new`, free with
/// `occur_options_free`. NULL wherever options are taken means the
/// defaults: strict, DST gaps shifted, the default step budget and
/// collection limit.
pub struct OccurOptions(BindingOptions);

/// A parsed recurrence set (opaque). Free with `occur_set_free`.
pub struct OccurSet(Set);

/// An iterator over a set (opaque), forward or reverse, with a
/// one-instance lookahead for `occur_iter_next_string` and the error that
/// poisoned it, if any. Free with `occur_iter_free`. It holds its own
/// copy of what it needs: freeing the set first is allowed.
pub struct OccurIter {
    dir: Dir,
    head: Option<Option<Value>>,
    poisoned: Option<c_int>,
    done: bool,
}

enum Dir {
    // Boxed: the forward cursor is large, the reverse one is not.
    Forward(Box<Values>),
    Reverse(RevValues),
}

impl OccurIter {
    fn new(dir: Dir) -> OccurIter {
        OccurIter {
            dir,
            head: None,
            poisoned: None,
            done: false,
        }
    }

    fn pull(&mut self) -> Option<Value> {
        let v = match &mut self.dir {
            Dir::Forward(it) => it.next(),
            Dir::Reverse(it) => it.next(),
        };
        self.done = v.is_none();
        v
    }

    fn peek(&mut self) -> Option<&Value> {
        if self.head.is_none() {
            let v = self.pull();
            self.head = Some(v);
        }
        self.head.as_ref().and_then(Option::as_ref)
    }

    fn take(&mut self) -> Option<Value> {
        match self.head.take() {
            Some(h) => h,
            None => self.pull(),
        }
    }

    fn end_code(&self) -> c_int {
        if !self.done || matches!(self.head, Some(Some(_))) {
            return OCCUR_END_NOT_YET;
        }
        match &self.dir {
            Dir::Forward(it) => it.end_reason().map_or(OCCUR_END_EXHAUSTED, end_code),
            Dir::Reverse(_) => OCCUR_END_EXHAUSTED,
        }
    }
}

/// One instance. `key` orders instances: Unix seconds for UTC and zoned
/// values, civil seconds since 1970-01-01 for DATE and floating values.
/// The local fields are the wall-clock time (after any DST gap shift);
/// `offset_seconds` is meaningful only for `OCCUR_UTC` and `OCCUR_ZONED`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OccurInstance {
    pub key: i64,
    /// `OCCUR_DATE`, `OCCUR_FLOATING`, `OCCUR_UTC` or `OCCUR_ZONED`.
    pub kind: i32,
    pub offset_seconds: i32,
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

/// One member of a set with its RECURRENCE-ID (its start before any
/// override), as `occur_set_between_instances` writes it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OccurInstancePair {
    pub start: OccurInstance,
    pub recurrence_id: OccurInstance,
}

impl From<&Value> for OccurInstance {
    fn from(v: &Value) -> OccurInstance {
        OccurInstance {
            key: v.key,
            kind: match v.kind {
                ValueKind::Date => OCCUR_DATE,
                ValueKind::Floating => OCCUR_FLOATING,
                ValueKind::Utc => OCCUR_UTC,
                ValueKind::Zoned => OCCUR_ZONED,
            },
            offset_seconds: v.offset.unwrap_or(0),
            year: v.year,
            month: i32::from(v.month),
            day: i32::from(v.day),
            hour: i32::from(v.hour),
            minute: i32::from(v.minute),
            second: i32::from(v.second),
        }
    }
}

impl From<&Instance> for OccurInstancePair {
    fn from(i: &Instance) -> OccurInstancePair {
        OccurInstancePair {
            start: OccurInstance::from(&i.start),
            recurrence_id: OccurInstance::from(&i.recurrence_id),
        }
    }
}

/// The `OCCUR_END_*` code of a bindings-core end reason name.
fn end_code(name: &str) -> c_int {
    match name {
        "count" => OCCUR_END_COUNT,
        "until" => OCCUR_END_UNTIL,
        "range-end" => OCCUR_END_RANGE,
        "empty-span" => OCCUR_END_EMPTY_SPAN,
        // "exhausted", and a reason added later until the ABI names it.
        _ => OCCUR_END_EXHAUSTED,
    }
}

// ---- errors ---------------------------------------------------------------

struct LastError {
    code: c_int,
    kind: CString,
    message: CString,
    detail: CString,
    property: Option<CString>,
    rfc: Option<CString>,
    position: i64,
}

thread_local! {
    static LAST: RefCell<Option<LastError>> = const { RefCell::new(None) };
}

/// A C string of `s`; an interior NUL (from caller input quoted in a
/// message) becomes U+FFFD.
fn c_string(s: &str) -> CString {
    CString::new(s.replace('\0', "\u{fffd}")).unwrap_or_default()
}

fn record(e: LastError) {
    LAST.with(|l| *l.borrow_mut() = Some(e));
}

fn simple_error(code: c_int, kind: &str, message: &str) -> c_int {
    record(LastError {
        code,
        kind: c_string(kind),
        message: c_string(message),
        detail: c_string(message),
        property: None,
        rfc: None,
        position: 0,
    });
    code
}

fn code_of(kind: ErrorKind) -> c_int {
    match kind {
        ErrorKind::StepBudgetExceeded => OCCUR_ERR_BUDGET,
        ErrorKind::LimitExceeded => OCCUR_ERR_LIMIT,
        ErrorKind::Usage => OCCUR_ERR_USAGE,
        _ => OCCUR_ERR_LIBRARY,
    }
}

/// Record a bindings-core error as the thread's last error; its code.
fn fail(e: BindingError) -> c_int {
    let d = e.details();
    let code = code_of(e.kind());
    record(LastError {
        code,
        kind: c_string(e.kind().as_str()),
        message: c_string(e.message()),
        detail: c_string(&d.message),
        property: d.property.as_deref().map(c_string),
        rfc: d.rfc.as_deref().map(c_string),
        position: d
            .position
            .map_or(0, |p| i64::try_from(p).unwrap_or(i64::MAX)),
    });
    code
}

fn null_arg(name: &str) -> c_int {
    simple_error(
        OCCUR_ERR_NULL,
        "usage",
        &format!("argument '{name}' is NULL"),
    )
}

fn panicked() -> c_int {
    simple_error(
        OCCUR_ERR_PANIC,
        "internal",
        "internal error (a panic was caught; please report it)",
    )
}

/// Run `f`, turning a caught panic into `OCCUR_ERR_PANIC`. Every entry
/// point that can reach library code goes through this.
fn guard<T>(f: impl FnOnce() -> Result<T, c_int>) -> Result<T, c_int> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|_| Err(panicked()))
}

/// A status code from a guarded call that returns a status.
fn status(r: Result<c_int, c_int>) -> c_int {
    r.unwrap_or_else(|code| code)
}

/// A borrowed UTF-8 argument.
///
/// # Safety
/// `p` is NULL or a NUL-terminated string that outlives the call.
unsafe fn str_arg<'a>(p: *const c_char, name: &str) -> Result<&'a str, c_int> {
    if p.is_null() {
        return Err(null_arg(name));
    }
    // SAFETY: checked non-null; NUL-terminated per the contract.
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .map_err(|_| simple_error(OCCUR_ERR_USAGE, "usage", &format!("'{name}' is not UTF-8")))
}

/// The options behind `opts`, or the defaults for NULL.
///
/// # Safety
/// `opts` is NULL or from `occur_options_new`.
unsafe fn options_arg(opts: *const OccurOptions) -> BindingOptions {
    if opts.is_null() {
        BindingOptions::new()
    } else {
        // SAFETY: valid per the contract.
        unsafe { &*opts }.0.clone()
    }
}

fn last<T>(f: impl FnOnce(Option<&LastError>) -> T) -> T {
    LAST.with(|l| f(l.borrow().as_ref()))
}

/// The `OCCUR_ERR_*` code of the last failed call on this thread, or
/// `OCCUR_OK` when none failed yet (or after `occur_last_error_clear`).
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_code() -> c_int {
    last(|e| e.map_or(OCCUR_OK, |e| e.code))
}

/// The kind of the last error on this thread: `rule`, `value`,
/// `unsupported`, `unbounded`, `out-of-range`, `step-budget-exceeded`,
/// `limit-exceeded`, `usage` or `internal`; "" when there is none. Valid
/// until the next failing call (or `occur_last_error_clear`) on this
/// thread; do not free.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_kind() -> *const c_char {
    last(|e| e.map_or(c"".as_ptr(), |e| e.kind.as_ptr()))
}

/// The last error on this thread as one plain line, without RFC or ADR
/// references (Amendment A-PD 5); "" when there is none. Lifetime as
/// `occur_last_error_kind`.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_message() -> *const c_char {
    last(|e| e.map_or(c"".as_ptr(), |e| e.message.as_ptr()))
}

/// The full technical message of the last error on this thread, RFC and
/// ADR references included; "" when there is none. Lifetime as
/// `occur_last_error_kind`.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_detail() -> *const c_char {
    last(|e| e.map_or(c"".as_ptr(), |e| e.detail.as_ptr()))
}

/// The iCalendar property the last error is about (`RRULE`, `DTSTART`,
/// ...), or NULL when unknown. Lifetime as `occur_last_error_kind`.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_property() -> *const c_char {
    last(|e| {
        e.and_then(|e| e.property.as_ref())
            .map_or(std::ptr::null(), |s| s.as_ptr())
    })
}

/// The RFC section of the last error (`RFC 5545` and the section
/// number), or NULL when unknown. Lifetime as `occur_last_error_kind`.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_rfc() -> *const c_char {
    last(|e| {
        e.and_then(|e| e.rfc.as_ref())
            .map_or(std::ptr::null(), |s| s.as_ptr())
    })
}

/// The 1-based rule part of the last error, or 0 when unknown.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_position() -> i64 {
    last(|e| e.map_or(0, |e| e.position))
}

/// Forget the last error on this thread.
#[unsafe(no_mangle)]
pub extern "C" fn occur_last_error_clear() {
    LAST.with(|l| *l.borrow_mut() = None);
}

// ---- library information -------------------------------------------------------

/// The ABI version of the linked library (`OCCUR_ABI_VERSION` of the
/// header it was built with).
#[unsafe(no_mangle)]
pub extern "C" fn occur_abi_version() -> u32 {
    OCCUR_ABI_VERSION
}

/// The IANA tzdb version bundled into the library ("2026f"). Static; do
/// not free. Results for zoned values are deterministic for a given
/// library version and this tzdb (ADR-0053).
#[unsafe(no_mangle)]
pub extern "C" fn occur_tzdb_version() -> *const c_char {
    static V: OnceLock<CString> = OnceLock::new();
    V.get_or_init(|| c_string(occur_bindings_core::tzdb_version()))
        .as_ptr()
}

/// The collection limit options start with (100000).
#[unsafe(no_mangle)]
pub extern "C" fn occur_default_collection_limit() -> usize {
    occur_bindings_core::DEFAULT_COLLECTION_LIMIT
}

/// The step budget options start with (ADR-0063).
#[unsafe(no_mangle)]
pub extern "C" fn occur_default_step_budget() -> u64 {
    occur_bindings_core::DEFAULT_STEP_BUDGET
}

// ---- options ------------------------------------------------------------------

/// New options with the defaults, or NULL if a panic was caught. Free with
/// `occur_options_free`.
#[unsafe(no_mangle)]
pub extern "C" fn occur_options_new() -> *mut OccurOptions {
    guard(|| Ok(Box::into_raw(Box::new(OccurOptions(BindingOptions::new())))))
        .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `opts` must be NULL or a pointer from `occur_options_new` that was not
/// freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_free(opts: *mut OccurOptions) {
    if !opts.is_null() {
        // SAFETY: allocated by Box::into_raw in occur_options_new.
        drop(unsafe { Box::from_raw(opts) });
    }
}

/// Apply `f` to the options behind `opts`; on error they are unchanged.
///
/// # Safety
/// `opts` is NULL or from `occur_options_new`, not used elsewhere during
/// the call.
unsafe fn set_option(
    opts: *mut OccurOptions,
    f: impl FnOnce(BindingOptions) -> Result<BindingOptions, c_int>,
) -> c_int {
    if opts.is_null() {
        return null_arg("opts");
    }
    // SAFETY: valid and exclusive per the contract.
    let o = unsafe { &mut *opts };
    status(guard(|| {
        o.0 = f(o.0.clone())?;
        Ok(OCCUR_OK)
    }))
}

/// The compatibility preset by name: `strict` (the default), `libical`,
/// `dateutil`, `rust-rrule`, `rrule-js`, `shipmonk` or `rfc8984`.
/// `OCCUR_ERR_USAGE` for an unknown name.
///
/// # Safety
/// `opts` from `occur_options_new`; `name` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_set_compat(
    opts: *mut OccurOptions,
    name: *const c_char,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        set_option(opts, |o| {
            let name = str_arg(name, "name")?;
            o.with_compat(name).map_err(fail)
        })
    }
}

/// The DST gap policy by name, `shift` (the default) or `skip`, applied on
/// top of the preset. `OCCUR_ERR_USAGE` for another name.
///
/// # Safety
/// `opts` from `occur_options_new`; `name` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_set_gap(
    opts: *mut OccurOptions,
    name: *const c_char,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        set_option(opts, |o| {
            let name = str_arg(name, "name")?;
            o.with_gap(name).map_err(fail)
        })
    }
}

/// The step budget: the most periods one query may visit (ADR-0063).
///
/// # Safety
/// `opts` from `occur_options_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_set_step_budget(
    opts: *mut OccurOptions,
    steps: u64,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { set_option(opts, |o| Ok(o.with_step_budget(steps))) }
}

/// The most instances a collecting call (`occur_set_between`,
/// `occur_set_between_instances`) returns before it fails with
/// `OCCUR_ERR_LIMIT`.
///
/// # Safety
/// `opts` from `occur_options_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_set_limit(opts: *mut OccurOptions, limit: usize) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { set_option(opts, |o| Ok(o.with_limit(limit))) }
}

/// Nonzero: skip unknown properties instead of rejecting them.
///
/// # Safety
/// `opts` from `occur_options_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_options_set_ignore_unknown(
    opts: *mut OccurOptions,
    on: c_int,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { set_option(opts, |o| Ok(o.with_ignore_unknown(on != 0))) }
}

// ---- sets ---------------------------------------------------------------------

/// Store a new set in `*out` (NULL first, so it is NULL on every failure).
///
/// # Safety
/// `out` is NULL or writable.
unsafe fn new_set(out: *mut *mut OccurSet, f: impl FnOnce() -> Result<Set, c_int>) -> c_int {
    if out.is_null() {
        return null_arg("out");
    }
    // SAFETY: checked non-null; writable per the contract.
    unsafe { *out = std::ptr::null_mut() };
    match guard(f) {
        Ok(set) => {
            // SAFETY: as above.
            unsafe { *out = Box::into_raw(Box::new(OccurSet(set))) };
            OCCUR_OK
        }
        Err(code) => code,
    }
}

/// Layer 1: one RRULE value (`FREQ=WEEKLY;BYDAY=MO`, without the
/// `RRULE:` name) and its DTSTART, which is required
/// (`20260105T090000`, `20260105T090000Z`,
/// `TZID=Europe/Berlin:20260105T090000`, `VALUE=DATE:20260105`). `opts`
/// may be NULL for the defaults. On success stores a new set in `*out`
/// (free it with `occur_set_free`) and returns `OCCUR_OK`; otherwise
/// `*out` is NULL and the return is an `OCCUR_ERR_*` code.
///
/// # Safety
/// `rule` and `dtstart` NUL-terminated strings; `opts` NULL or from
/// `occur_options_new`; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_parse(
    rule: *const c_char,
    dtstart: *const c_char,
    opts: *const OccurOptions,
    out: *mut *mut OccurSet,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        new_set(out, || {
            let rule = str_arg(rule, "rule")?;
            if dtstart.is_null() {
                return Err(simple_error(
                    OCCUR_ERR_NULL,
                    "usage",
                    "argument 'dtstart' is NULL; a DTSTART is required",
                ));
            }
            let dtstart = str_arg(dtstart, "dtstart")?;
            Set::from_rule(rule, dtstart, &options_arg(opts)).map_err(fail)
        })
    }
}

/// Parse content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE; one per
/// line). RSCALE calendars are provided by ICU4X. `opts` may be NULL.
/// Ownership and errors as `occur_parse`.
///
/// # Safety
/// `text` a NUL-terminated string; `opts` NULL or from
/// `occur_options_new`; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_parse(
    text: *const c_char,
    opts: *const OccurOptions,
    out: *mut *mut OccurSet,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        new_set(out, || {
            let text = str_arg(text, "text")?;
            Set::parse(text, &options_arg(opts)).map_err(fail)
        })
    }
}

/// # Safety
/// `set` must be NULL or a pointer from `occur_parse` / `occur_set_parse`
/// that was not freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_free(set: *mut OccurSet) {
    if !set.is_null() {
        // SAFETY: allocated by Box::into_raw in new_set.
        drop(unsafe { Box::from_raw(set) });
    }
}

/// Add an override (ADR-0037): the instance at `recurrence_id` moves to
/// `start`, or is cancelled when `start` is NULL. Nonzero
/// `this_and_future` is `RANGE=THISANDFUTURE`. Values are DTSTART-style
/// strings as in `occur_parse`. On error the set is unchanged.
///
/// # Safety
/// `set` from `occur_parse` / `occur_set_parse`, not used by another
/// thread during the call; `recurrence_id` a NUL-terminated string;
/// `start` NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_add_override(
    set: *mut OccurSet,
    recurrence_id: *const c_char,
    start: *const c_char,
    this_and_future: c_int,
) -> c_int {
    if set.is_null() {
        return null_arg("set");
    }
    // SAFETY: valid and exclusive per the contract.
    let set = unsafe { &mut *set };
    status(guard(|| {
        // SAFETY: forwarded contract.
        let rid = unsafe { str_arg(recurrence_id, "recurrence_id") }?;
        let start = if start.is_null() {
            None
        } else {
            // SAFETY: forwarded contract.
            Some(unsafe { str_arg(start, "start") }?)
        };
        set.0 = set
            .0
            .clone()
            .with_override(rid, start, this_and_future != 0)
            .map_err(fail)?;
        Ok(OCCUR_OK)
    }))
}

/// The set behind `set`, or `OCCUR_ERR_NULL`.
///
/// # Safety
/// `set` is NULL or valid for the call.
unsafe fn set_arg<'a>(set: *const OccurSet) -> Result<&'a Set, c_int> {
    if set.is_null() {
        return Err(null_arg("set"));
    }
    // SAFETY: valid per the contract.
    Ok(&unsafe { &*set }.0)
}

/// Write `v` to `*out`.
///
/// # Safety
/// `out` is non-null and writable.
unsafe fn put(out: *mut OccurInstance, v: &Value) {
    // SAFETY: per the contract.
    unsafe { *out = OccurInstance::from(v) };
}

/// DTSTART as an instance (its `kind` tells how the set's keys count).
/// `OCCUR_OK` and fills `*out`, or an `OCCUR_ERR_*` code.
///
/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_dtstart(set: *const OccurSet, out: *mut OccurInstance) -> c_int {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return code,
    };
    if out.is_null() {
        return null_arg("out");
    }
    status(guard(|| {
        let v = s.dtstart().map_err(fail)?;
        // SAFETY: checked non-null.
        unsafe { put(out, &v) };
        Ok(OCCUR_OK)
    }))
}

// ---- iteration ---------------------------------------------------------------

/// Store a new iterator in `*out`.
///
/// # Safety
/// `set` valid or NULL; `out` writable or NULL.
unsafe fn new_iter(
    set: *const OccurSet,
    out: *mut *mut OccurIter,
    f: impl FnOnce(&Set) -> Result<Dir, c_int>,
) -> c_int {
    if out.is_null() {
        return null_arg("out");
    }
    // SAFETY: checked non-null; writable per the contract.
    unsafe { *out = std::ptr::null_mut() };
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return code,
    };
    match guard(|| f(s)) {
        Ok(dir) => {
            // SAFETY: as above.
            unsafe { *out = Box::into_raw(Box::new(OccurIter::new(dir))) };
            OCCUR_OK
        }
        Err(code) => code,
    }
}

/// Creates a forward iterator in `*out` (free it with `occur_iter_free`).
/// Returns `OCCUR_OK`; on failure an `OCCUR_ERR_*` code, with `*out` set
/// to NULL when `out` is not NULL.
///
/// # Safety
/// `set` NULL or from `occur_parse` / `occur_set_parse`; `out` NULL or
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_new(set: *const OccurSet, out: *mut *mut OccurIter) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        new_iter(set, out, |s| {
            Ok(Dir::Forward(Box::new(s.iter().map_err(fail)?)))
        })
    }
}

/// Creates a reverse iterator (latest first) in `*out`. Every RRULE needs
/// COUNT or UNTIL, else `OCCUR_ERR_LIBRARY` with kind `unbounded`. Its
/// end reason is `OCCUR_END_EXHAUSTED`. Ownership as `occur_iter_new`.
///
/// # Safety
/// As `occur_iter_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_iter_rev(
    set: *const OccurSet,
    out: *mut *mut OccurIter,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { new_iter(set, out, |s| Ok(Dir::Reverse(s.iter_rev().map_err(fail)?))) }
}

/// Advance `it`; a caught panic poisons it. A poisoned iterator returns
/// its error again on every call (ADR-0057), never the end.
fn advance(it: &mut OccurIter) -> Result<Option<Value>, c_int> {
    if let Some(code) = it.poisoned {
        return Err(code);
    }
    guard(|| Ok(it.take())).map_err(|code| poison(it, code))
}

fn poison(it: &mut OccurIter, code: c_int) -> c_int {
    it.poisoned = Some(code);
    code
}

/// `OCCUR_SOME` and fills `*out`; `OCCUR_NONE` at the end;
/// `OCCUR_ERR_NULL` when `it` or `out` is NULL (the iterator is NOT
/// advanced); `OCCUR_ERR_PANIC`, after which the iterator is poisoned and
/// every later call returns the same error.
///
/// # Safety
/// `it` NULL or from `occur_iter_new` / `occur_set_iter_rev`; `out` NULL
/// or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_next(it: *mut OccurIter, out: *mut OccurInstance) -> c_int {
    // Check every argument before advancing, so a bad call never drops an
    // instance.
    if it.is_null() {
        return null_arg("it");
    }
    if out.is_null() {
        return null_arg("out");
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &mut *it };
    match advance(it) {
        Ok(Some(v)) => {
            // SAFETY: checked non-null.
            unsafe { put(out, &v) };
            OCCUR_SOME
        }
        Ok(None) => OCCUR_NONE,
        Err(code) => code,
    }
}

/// Writes the next instance's RFC 3339 form (with `[zone]` for zoned
/// values) into `buf` and advances; returns the length excluding the NUL
/// (the text is truncated to fit when `buf_len` is too small). With `buf`
/// NULL or `buf_len` 0 it returns the length without advancing, so a
/// buffer can be sized first. Returns 0 at the end. On error returns the
/// `OCCUR_ERR_*` code converted to `size_t`; `OCCUR_STRING_ERR(n)` turns
/// a return value back into the code, or 0 for a length.
///
/// # Safety
/// `it` NULL or from `occur_iter_new` / `occur_set_iter_rev`; `buf` NULL
/// or `buf_len` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_next_string(
    it: *mut OccurIter,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    if it.is_null() {
        return string_err(null_arg("it"));
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &mut *it };
    if let Some(code) = it.poisoned {
        return string_err(code);
    }
    let text = match guard(|| Ok(it.peek().map(Value::to_string))) {
        Ok(Some(text)) => text,
        Ok(None) => return 0,
        Err(code) => return string_err(poison(it, code)),
    };
    if buf.is_null() || buf_len == 0 {
        return text.len();
    }
    // SAFETY: `buf` holds `buf_len` writable bytes per the contract.
    unsafe { write_truncated(buf, buf_len, &text) };
    if let Err(code) = advance(it) {
        return string_err(code);
    }
    text.len()
}

/// Copy `text` into `buf`, truncated to `buf_len - 1` bytes, with a NUL.
///
/// # Safety
/// `buf` non-null with `buf_len > 0` writable bytes.
unsafe fn write_truncated(buf: *mut c_char, buf_len: usize, text: &str) {
    let n = text.len().min(buf_len - 1);
    // SAFETY: n < buf_len.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buf.cast::<u8>(), n);
        *buf.add(n) = 0;
    }
}

/// An `OCCUR_ERR_*` code as `occur_iter_next_string` returns it.
fn string_err(code: c_int) -> usize {
    code as isize as usize
}

/// Why the iterator ended: an `OCCUR_END_*` code once `occur_iter_next`
/// or `occur_iter_next_string` reported the end, `OCCUR_END_NOT_YET`
/// before that, `OCCUR_ERR_NULL` when `it` is NULL, or the error that
/// poisoned it.
///
/// # Safety
/// `it` NULL or from `occur_iter_new` / `occur_set_iter_rev`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_end_reason(it: *const OccurIter) -> c_int {
    if it.is_null() {
        return null_arg("it");
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &*it };
    it.poisoned.unwrap_or_else(|| it.end_code())
}

/// # Safety
/// `it` NULL or from `occur_iter_new` / `occur_set_iter_rev`, not freed
/// yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_free(it: *mut OccurIter) {
    if !it.is_null() {
        // SAFETY: allocated by Box::into_raw in new_iter.
        drop(unsafe { Box::from_raw(it) });
    }
}

// ---- queries ---------------------------------------------------------------------

/// Write up to `cap` items of `v` to `out` (when not NULL) and return the
/// count.
///
/// # Safety
/// `out` NULL or `cap` writable elements.
unsafe fn write_all<S, T: for<'a> From<&'a S>>(v: &[S], out: *mut T, cap: usize) -> i64 {
    if !out.is_null() {
        for (i, x) in v.iter().take(cap).enumerate() {
            // SAFETY: i < cap.
            unsafe { *out.add(i) = T::from(x) };
        }
    }
    i64::try_from(v.len()).unwrap_or(i64::MAX)
}

/// The instances with `lo <= key < hi`. Writes up to `cap` into `out`
/// (pass `out` NULL and `cap` 0 to count) and returns how many the window
/// holds (>= 0). When the window holds more than the collection limit
/// returns `OCCUR_ERR_LIMIT`; other errors as the `OCCUR_ERR_*` codes
/// (`OCCUR_ERR_NULL` for `set` NULL, or `out` NULL with `cap > 0`).
///
/// # Safety
/// `set` valid; `out` NULL or `cap` writable elements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_between(
    set: *const OccurSet,
    lo: i64,
    hi: i64,
    out: *mut OccurInstance,
    cap: usize,
) -> i64 {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return i64::from(code),
    };
    if out.is_null() && cap > 0 {
        return i64::from(null_arg("out"));
    }
    guard(|| {
        let v = s
            .between_half_open(lo, hi)
            .and_then(|c| c.into_result(s.limit()))
            .map_err(fail)?;
        // SAFETY: forwarded contract.
        Ok(unsafe { write_all(&v, out, cap) })
    })
    .unwrap_or_else(i64::from)
}

/// As `occur_set_between`, with each instance's RECURRENCE-ID (its start
/// before any override), so moved instances can be matched to their
/// originals.
///
/// # Safety
/// `set` valid; `out` NULL or `cap` writable elements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_between_instances(
    set: *const OccurSet,
    lo: i64,
    hi: i64,
    out: *mut OccurInstancePair,
    cap: usize,
) -> i64 {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return i64::from(code),
    };
    if out.is_null() && cap > 0 {
        return i64::from(null_arg("out"));
    }
    guard(|| {
        let v = s
            .between_instances(lo, hi)
            .and_then(|c| c.into_result(s.limit()))
            .map_err(fail)?;
        // SAFETY: forwarded contract.
        Ok(unsafe { write_all(&v, out, cap) })
    })
    .unwrap_or_else(i64::from)
}

/// An optional value as `OCCUR_SOME` (written to `*out`) or `OCCUR_NONE`.
///
/// # Safety
/// `set` valid or NULL; `out` writable or NULL.
unsafe fn some_or_none(
    set: *const OccurSet,
    out: *mut OccurInstance,
    f: impl FnOnce(&Set) -> occur_bindings_core::Result<Option<Value>>,
) -> c_int {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return code,
    };
    if out.is_null() {
        return null_arg("out");
    }
    status(guard(|| match f(s).map_err(fail)? {
        Some(v) => {
            // SAFETY: checked non-null.
            unsafe { put(out, &v) };
            Ok(OCCUR_SOME)
        }
        None => Ok(OCCUR_NONE),
    }))
}

/// The first instance after `key` (at or after it when `inclusive` is
/// nonzero): `OCCUR_SOME` and fills `*out`, `OCCUR_NONE` if there is
/// none (`*out` untouched), or an `OCCUR_ERR_*` code.
///
/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_after(
    set: *const OccurSet,
    key: i64,
    inclusive: c_int,
    out: *mut OccurInstance,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { some_or_none(set, out, |s| s.after(key, inclusive != 0)) }
}

/// The last instance before `key` (at or before it when `inclusive` is
/// nonzero). Returns as `occur_set_after`.
///
/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_before(
    set: *const OccurSet,
    key: i64,
    inclusive: c_int,
    out: *mut OccurInstance,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { some_or_none(set, out, |s| s.before(key, inclusive != 0)) }
}

/// `OCCUR_SOME` and fills `*out` if the set has an n-th instance
/// (0-based); `OCCUR_NONE` if it has fewer (`*out` untouched); or an
/// `OCCUR_ERR_*` code.
///
/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_nth(
    set: *const OccurSet,
    n: u64,
    out: *mut OccurInstance,
) -> c_int {
    // SAFETY: forwarded contract.
    unsafe { some_or_none(set, out, |s| s.nth(n)) }
}

/// Like `occur_set_nth`; on `OCCUR_NONE` also writes the `OCCUR_END_*`
/// reason the set has no n-th instance into `*end` (`OCCUR_END_RANGE`
/// when it would lie past the supported range, `OCCUR_END_BEYOND_COUNT`
/// when COUNT bounds every RRULE and the reason was not computed).
/// `*out` is untouched then, and `*end` on `OCCUR_SOME`.
///
/// # Safety
/// `set` valid; `out` and `end` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_nth_or_end(
    set: *const OccurSet,
    n: u64,
    out: *mut OccurInstance,
    end: *mut c_int,
) -> c_int {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return code,
    };
    if out.is_null() {
        return null_arg("out");
    }
    if end.is_null() {
        return null_arg("end");
    }
    status(guard(|| {
        let (code, why) = match s.nth_or_end(n).map_err(fail)? {
            NthOrEnd::Instance(v) => {
                // SAFETY: checked non-null.
                unsafe { put(out, &v) };
                return Ok(OCCUR_SOME);
            }
            NthOrEnd::End(name) => (OCCUR_NONE, end_code(name)),
            NthOrEnd::Beyond(_) => (OCCUR_NONE, OCCUR_END_BEYOND_COUNT),
        };
        // SAFETY: checked non-null.
        unsafe { *end = why };
        Ok(code)
    }))
}

/// `OCCUR_SOME` if an instance starts exactly at `key`, `OCCUR_NONE` if
/// not, or an `OCCUR_ERR_*` code.
///
/// # Safety
/// `set` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_contains(set: *const OccurSet, key: i64) -> c_int {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => return code,
    };
    status(guard(|| {
        Ok(if s.contains(key).map_err(fail)? {
            OCCUR_SOME
        } else {
            OCCUR_NONE
        })
    }))
}

/// The value a DTSTART-style string stands for (`20260105T090000Z`,
/// `TZID=Europe/Berlin:20260105T090000`, `VALUE=DATE:20260105`, ...),
/// with the key an instance at that time has: use it to turn a date into
/// a key for `occur_set_between`, `occur_set_after` or
/// `occur_set_contains`. `OCCUR_OK` and fills `*out`, or an `OCCUR_ERR_*`
/// code.
///
/// # Safety
/// `value` a NUL-terminated string; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_parse_key(value: *const c_char, out: *mut OccurInstance) -> c_int {
    if out.is_null() {
        return null_arg("out");
    }
    status(guard(|| {
        // SAFETY: forwarded contract.
        let value = unsafe { str_arg(value, "value") }?;
        let v = occur_bindings_core::parse_key(value).map_err(fail)?;
        // SAFETY: checked non-null.
        unsafe { put(out, &v) };
        Ok(OCCUR_OK)
    }))
}

// ---- strings ---------------------------------------------------------------------

/// Store an owned C string in `*out`.
///
/// # Safety
/// `out` NULL or writable.
unsafe fn new_string(out: *mut *mut c_char, f: impl FnOnce() -> Result<String, c_int>) -> c_int {
    if out.is_null() {
        return null_arg("out");
    }
    // SAFETY: checked non-null; writable per the contract.
    unsafe { *out = std::ptr::null_mut() };
    match guard(f) {
        Ok(s) => {
            // SAFETY: as above.
            unsafe { *out = c_string(&s).into_raw() };
            OCCUR_OK
        }
        Err(code) => code,
    }
}

/// An RRULE value in English (English only; the wording may change).
/// On success stores a new string in `*out`, which the caller frees with
/// `occur_string_free`, and returns `OCCUR_OK`; otherwise `*out` is NULL.
///
/// # Safety
/// `rule` a NUL-terminated string; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_rule_to_text(rule: *const c_char, out: *mut *mut c_char) -> c_int {
    // SAFETY: forwarded contract.
    unsafe {
        new_string(out, || {
            let rule = str_arg(rule, "rule")?;
            occur_bindings_core::rule_to_text(rule).map_err(fail)
        })
    }
}

/// The set as content lines (DTSTART, RRULE, RDATE, EXDATE), joined with
/// "\n". Ownership as `occur_rule_to_text`.
///
/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_to_ics(set: *const OccurSet, out: *mut *mut c_char) -> c_int {
    // SAFETY: forwarded contract.
    let s = match unsafe { set_arg(set) } {
        Ok(s) => s,
        Err(code) => {
            if !out.is_null() {
                // SAFETY: checked non-null; writable per the contract.
                unsafe { *out = std::ptr::null_mut() };
            }
            return code;
        }
    };
    // SAFETY: forwarded contract.
    unsafe { new_string(out, || Ok(s.to_ics_lines().map_err(fail)?.join("\n"))) }
}

/// Free a string the library returned (`occur_rule_to_text`,
/// `occur_set_to_ics`). NULL is allowed.
///
/// # Safety
/// `s` NULL or a string from this library, not freed yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: allocated by CString::into_raw in new_string.
        drop(unsafe { CString::from_raw(s) });
    }
}

#[cfg(test)]
mod tests;
