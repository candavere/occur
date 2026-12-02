// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Stable C ABI for Occur (ADR-0041). See `include/occur.h`.
//!
//! Every function catches panics at the boundary and reports them as an
//! error return; no Rust panic unwinds into C.
//!
//! ABI version 2 (ADR-0041): status-returning functions use the
//! `OCCUR_*` codes below, so "no instance" is never confused with an
//! error, and no function advances an iterator before its arguments are
//! checked.
//!
//! ABI version 3 (ADR-0057): an iterator reports why it ended
//! (`occur_iter_end_reason`, including the end of the supported range),
//! `occur_set_nth_or_end` says why the set has no n-th instance, an
//! iterator that returned an error is poisoned and keeps returning that
//! error, and `occur_tzdb_version` names the bundled tzdb.

use occur::{EndReason, GapPolicy, Nth, Occurrence, Options, RecurrenceSet};
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

pub struct OccurSet(RecurrenceSet);

/// An iterator with a one-instance lookahead (for
/// `occur_iter_next_string`) and the error that poisoned it, if any.
pub struct OccurIter {
    it: occur::Iter,
    head: Option<Option<Occurrence>>,
    poisoned: Option<c_int>,
}

impl OccurIter {
    fn peek(&mut self) -> Option<&Occurrence> {
        if self.head.is_none() {
            self.head = Some(self.it.next());
        }
        self.head.as_ref().and_then(Option::as_ref)
    }
    fn next(&mut self) -> Option<Occurrence> {
        match self.head.take() {
            Some(h) => h,
            None => self.it.next(),
        }
    }
    fn end_reason(&self) -> Option<EndReason> {
        match self.head {
            Some(Some(_)) => None,
            _ => self.it.end_reason(),
        }
    }
}

/// An instance was produced (`occur_iter_next`, `occur_set_nth`,
/// `occur_set_contains`).
pub const OCCUR_SOME: c_int = 1;
/// Success with nothing to report: the iterator is finished, the set has
/// no n-th instance, the key is not an instance, or (for
/// `occur_iter_new`) the call succeeded.
pub const OCCUR_NONE: c_int = 0;
/// A required pointer argument was NULL. Nothing was consumed.
pub const OCCUR_ERR_NULL: c_int = -1;
/// The library reported an error (for example an unbounded reverse
/// iteration or an out-of-range value).
pub const OCCUR_ERR_LIBRARY: c_int = -2;
/// A Rust panic was caught at the boundary (a bug; please report it).
pub const OCCUR_ERR_PANIC: c_int = -3;

/// End reasons (ABI 3, ADR-0057), as `occur_iter_end_reason` and
/// `occur_set_nth_or_end` report them.
/// The iterator has not ended yet.
pub const OCCUR_END_NOT_YET: c_int = 0;
/// Every member was produced (no RRULE, or a bounded expansion).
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
/// allows; the reason the set ends was not computed (round 7, ADR-0063).
pub const OCCUR_END_BEYOND_COUNT: c_int = 6;

fn end_code(r: EndReason) -> c_int {
    match r {
        EndReason::Exhausted => OCCUR_END_EXHAUSTED,
        EndReason::Count => OCCUR_END_COUNT,
        EndReason::Until => OCCUR_END_UNTIL,
        EndReason::RangeEnd => OCCUR_END_RANGE,
        EndReason::EmptySpan => OCCUR_END_EMPTY_SPAN,
        // EndReason is #[non_exhaustive] (round 7); a reason added later
        // reads as exhausted until the ABI names it.
        _ => OCCUR_END_EXHAUSTED,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OccurInstance {
    pub key: i64,
    pub kind: i32,
    pub offset_seconds: i32,
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

impl From<&Occurrence> for OccurInstance {
    fn from(o: &Occurrence) -> OccurInstance {
        let l = o.local();
        OccurInstance {
            key: o.key(),
            kind: match o {
                Occurrence::Date(_) => 0,
                Occurrence::Floating(_) => 1,
                Occurrence::Utc(_) => 2,
                Occurrence::Zoned(_) => 3,
                _ => -1,
            },
            offset_seconds: o.offset_seconds().unwrap_or(0),
            year: l.date.year,
            month: l.date.month as i32,
            day: l.date.day as i32,
            hour: l.hour as i32,
            minute: l.minute as i32,
            second: l.second as i32,
        }
    }
}

fn write_err(err: *mut c_char, len: usize, msg: &str) {
    if err.is_null() || len == 0 {
        return;
    }
    let n = msg.len().min(len - 1);
    // SAFETY: the caller guarantees `err` points to `len` writable bytes.
    unsafe {
        std::ptr::copy_nonoverlapping(msg.as_ptr(), err.cast::<u8>(), n);
        *err.add(n) = 0;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn occur_abi_version() -> u32 {
    3
}

/// The IANA tzdb version bundled into this build (ADR-0053), as a static
/// NUL-terminated string the caller must not free.
#[unsafe(no_mangle)]
pub extern "C" fn occur_tzdb_version() -> *const c_char {
    static V: OnceLock<CString> = OnceLock::new();
    V.get_or_init(|| {
        // INVARIANT: a tzdb version string ("2026f") has no NUL byte.
        CString::new(occur::tzdb_version()).expect("no NUL")
    })
    .as_ptr()
}

/// # Safety
/// `text` must be a valid NUL-terminated string; `err` must be NULL or
/// point to `err_len` writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_parse(
    text: *const c_char,
    gap_skip: c_int,
    err: *mut c_char,
    err_len: usize,
) -> *mut OccurSet {
    let r = catch_unwind(AssertUnwindSafe(|| {
        if text.is_null() {
            return Err("text is NULL".to_string());
        }
        // SAFETY: checked non-null; the caller guarantees NUL termination.
        let s = unsafe { CStr::from_ptr(text) }
            .to_str()
            .map_err(|_| "text is not UTF-8".to_string())?;
        let opts = Options::default()
            .with_calendars(Arc::new(occur_icu::IcuCalendars))
            .with_gap(if gap_skip != 0 {
                GapPolicy::Skip
            } else {
                GapPolicy::Shift
            });
        RecurrenceSet::parse_with(s, &opts).map_err(|e| e.to_string())
    }));
    match r {
        Ok(Ok(set)) => Box::into_raw(Box::new(OccurSet(set))),
        Ok(Err(m)) => {
            write_err(err, err_len, &m);
            std::ptr::null_mut()
        }
        Err(_) => {
            write_err(err, err_len, "internal error (panic)");
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `set` must be NULL or a pointer returned by `occur_set_parse`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_free(set: *mut OccurSet) {
    if !set.is_null() {
        // SAFETY: allocated by Box::into_raw in occur_set_parse.
        drop(unsafe { Box::from_raw(set) });
    }
}

/// # Safety
/// `set` must be NULL or a valid pointer from `occur_set_parse`; `out`
/// must be NULL or writable. On success `*out` receives a new iterator
/// (free it with `occur_iter_free`); otherwise `*out` is set to NULL when
/// `out` is not NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_new(set: *const OccurSet, out: *mut *mut OccurIter) -> c_int {
    if out.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: checked non-null; writable per the contract.
    unsafe { *out = std::ptr::null_mut() };
    if set.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: valid per the contract.
    let set = unsafe { &*set };
    match status(catch_unwind(AssertUnwindSafe(|| set.0.iter()))) {
        Ok(it) => {
            // SAFETY: checked non-null above.
            let it = OccurIter {
                it,
                head: None,
                poisoned: None,
            };
            unsafe { *out = Box::into_raw(Box::new(it)) };
            OCCUR_NONE
        }
        Err(code) => code,
    }
}

/// Map a caught call to its value or to the `OCCUR_ERR_*` code it earns.
/// Every status-returning entry point goes through this one function, so
/// the unit tests below cover the library-error and panic paths that the
/// public parser cannot provoke.
fn status<T>(r: std::thread::Result<Result<T, occur::Error>>) -> Result<T, c_int> {
    match r {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(_)) => Err(OCCUR_ERR_LIBRARY),
        Err(_) => Err(OCCUR_ERR_PANIC),
    }
}

/// Advance `it`, mapping a caught panic to `Err`. An iterator that
/// returned an error is poisoned: every later call returns the same error
/// (ADR-0057), never `OCCUR_NONE`.
fn advance(it: &mut OccurIter) -> Result<Option<Occurrence>, c_int> {
    if let Some(code) = it.poisoned {
        return Err(code);
    }
    catch_unwind(AssertUnwindSafe(|| it.next())).map_err(|_| poison(it, OCCUR_ERR_PANIC))
}

fn poison(it: &mut OccurIter, code: c_int) -> c_int {
    it.poisoned = Some(code);
    code
}

/// # Safety
/// `it` must be NULL or come from `occur_iter_new`; `out` must be NULL or
/// writable.
///
/// Returns `OCCUR_SOME` and fills `*out`, `OCCUR_NONE` at the end, or
/// `OCCUR_ERR_NULL` without advancing when `it` or `out` is NULL. After an
/// `OCCUR_ERR_PANIC` the iterator is poisoned and returns it again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_next(it: *mut OccurIter, out: *mut OccurInstance) -> c_int {
    // Check every argument before advancing, so a bad call never drops an
    // instance (review finding).
    if it.is_null() || out.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &mut *it };
    match advance(it) {
        Ok(Some(o)) => {
            // SAFETY: checked non-null.
            unsafe { *out = OccurInstance::from(&o) };
            OCCUR_SOME
        }
        Ok(None) => OCCUR_NONE,
        Err(code) => code,
    }
}

/// # Safety
/// `it` must be NULL or come from `occur_iter_new`; `buf` must be NULL or
/// point to `buf_len` writable bytes.
///
/// Returns the length (excluding the NUL) of the next instance's text and
/// writes it, truncated to fit, into `buf`. With `buf` NULL or `buf_len`
/// 0 it only reports the length and does not advance, so callers can size
/// a buffer first. Returns 0 at the end (instance texts are never empty).
///
/// Errors come back as the `OCCUR_ERR_*` code converted to `size_t`
/// (`(size_t)OCCUR_ERR_NULL` when `it` is NULL, `(size_t)OCCUR_ERR_PANIC`
/// when a panic was caught), so they are distinct from every length; the
/// header's `OCCUR_STRING_ERR(n)` macro turns a return value back into the
/// code, or 0 for a length. The signature is unchanged from ABI v2
/// (ADR-0041); earlier builds returned 0 on these error paths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_next_string(
    it: *mut OccurIter,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    if it.is_null() {
        return string_err(OCCUR_ERR_NULL);
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &mut *it };
    if let Some(code) = it.poisoned {
        return string_err(code);
    }
    let peek = catch_unwind(AssertUnwindSafe(|| it.peek().map(|o| o.to_string())));
    let text = match string_status(peek) {
        Ok(Some(text)) => text,
        Ok(None) => return 0,
        Err(code) => return string_err(poison(it, code)),
    };
    if buf.is_null() || buf_len == 0 {
        return text.len();
    }
    write_err(buf, buf_len, &text);
    if let Err(code) = advance(it) {
        return string_err(code);
    }
    text.len()
}

/// An `OCCUR_ERR_*` code as `occur_iter_next_string` returns it.
fn string_err(code: c_int) -> usize {
    code as isize as usize
}

/// The peeked text, or the code a caught panic earns.
fn string_status(r: std::thread::Result<Option<String>>) -> Result<Option<String>, c_int> {
    r.map_err(|_| OCCUR_ERR_PANIC)
}

/// # Safety
/// `it` must be NULL or come from `occur_iter_new`.
///
/// Why the iterator ended: one of the `OCCUR_END_*` codes once
/// `occur_iter_next` (or `occur_iter_next_string`) has reported the end,
/// `OCCUR_END_NOT_YET` before that, `OCCUR_ERR_NULL` when `it` is NULL,
/// or the poisoning error.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_end_reason(it: *const OccurIter) -> c_int {
    if it.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: checked non-null; valid per the contract.
    let it = unsafe { &*it };
    if let Some(code) = it.poisoned {
        return code;
    }
    it.end_reason().map_or(OCCUR_END_NOT_YET, end_code)
}

/// # Safety
/// `it` must be NULL or come from `occur_iter_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_iter_free(it: *mut OccurIter) {
    if !it.is_null() {
        // SAFETY: allocated by Box::into_raw in occur_iter_new.
        drop(unsafe { Box::from_raw(it) });
    }
}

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
    if set.is_null() || (out.is_null() && cap > 0) {
        return OCCUR_ERR_NULL as i64;
    }
    // SAFETY: valid per the contract.
    let set = unsafe { &*set };
    match status(catch_unwind(AssertUnwindSafe(|| {
        set.0.between_keys(lo, hi)
    }))) {
        Ok(v) => {
            if !out.is_null() {
                for (i, o) in v.iter().take(cap).enumerate() {
                    // SAFETY: i < cap.
                    unsafe { *out.add(i) = OccurInstance::from(o) };
                }
            }
            v.len() as i64
        }
        Err(code) => code as i64,
    }
}

/// # Safety
/// `set` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_contains(set: *const OccurSet, key: i64) -> c_int {
    if set.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: valid per the contract.
    let set = unsafe { &*set };
    match status(catch_unwind(AssertUnwindSafe(|| {
        set.0.between_keys(key, key.saturating_add(1))
    }))) {
        Ok(v) if v.iter().any(|o| o.key() == key) => OCCUR_SOME,
        Ok(_) => OCCUR_NONE,
        Err(code) => code,
    }
}

/// # Safety
/// `set` valid; `out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_nth(
    set: *const OccurSet,
    n: u64,
    out: *mut OccurInstance,
) -> c_int {
    if set.is_null() || out.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: valid per the contract.
    let set = unsafe { &*set };
    match status(catch_unwind(AssertUnwindSafe(|| set.0.nth(n)))) {
        Ok(Some(o)) => {
            // SAFETY: checked non-null.
            unsafe { *out = OccurInstance::from(&o) };
            OCCUR_SOME
        }
        Ok(None) => OCCUR_NONE,
        Err(code) => code,
    }
}

/// # Safety
/// `set` valid; `out` and `end` writable.
///
/// Like `occur_set_nth`, and on `OCCUR_NONE` also writes to `*end` the
/// `OCCUR_END_*` code that says why the set has no n-th instance, for
/// example `OCCUR_END_RANGE` when it lies past the supported range
/// (ADR-0057). `*out` is untouched then, and `*end` on `OCCUR_SOME`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn occur_set_nth_or_end(
    set: *const OccurSet,
    n: u64,
    out: *mut OccurInstance,
    end: *mut c_int,
) -> c_int {
    if set.is_null() || out.is_null() || end.is_null() {
        return OCCUR_ERR_NULL;
    }
    // SAFETY: valid per the contract.
    let set = unsafe { &*set };
    match status(catch_unwind(AssertUnwindSafe(|| set.0.nth_or_end(n)))) {
        Ok(Nth::Instance(o)) => {
            // SAFETY: checked non-null.
            unsafe { *out = OccurInstance::from(&o) };
            OCCUR_SOME
        }
        Ok(Nth::End(why)) => {
            // SAFETY: checked non-null.
            unsafe { *end = end_code(why) };
            OCCUR_NONE
        }
        Ok(_) => {
            // Nth::Beyond (and any later variant): no member at `n`.
            // SAFETY: checked non-null.
            unsafe { *end = OCCUR_END_BEYOND_COUNT };
            OCCUR_NONE
        }
        Err(code) => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_error_and_panic_get_distinct_codes() {
        assert_eq!(status::<u8>(Ok(Ok(7))), Ok(7));
        assert_eq!(
            status::<u8>(Ok(Err(occur::Error::Unbounded))),
            Err(OCCUR_ERR_LIBRARY)
        );
        let caught = catch_unwind(|| -> Result<u8, occur::Error> { panic!("boom") });
        assert_eq!(status(caught), Err(OCCUR_ERR_PANIC));
        let codes = [
            OCCUR_SOME,
            OCCUR_NONE,
            OCCUR_ERR_NULL,
            OCCUR_ERR_LIBRARY,
            OCCUR_ERR_PANIC,
        ];
        for (i, a) in codes.iter().enumerate() {
            assert!(codes[i + 1..].iter().all(|b| a != b));
        }
    }

    #[test]
    fn end_codes_are_distinct_and_positive() {
        let all = [
            EndReason::Exhausted,
            EndReason::Count,
            EndReason::Until,
            EndReason::RangeEnd,
            EndReason::EmptySpan,
        ];
        let codes: Vec<c_int> = all.iter().map(|r| end_code(*r)).collect();
        for (i, a) in codes.iter().enumerate() {
            assert!(*a > OCCUR_END_NOT_YET);
            assert!(codes[i + 1..].iter().all(|b| a != b));
        }
    }

    #[test]
    fn a_poisoned_iterator_keeps_returning_its_error() {
        // ADR-0057: after an error the iterator never reports the end.
        let set =
            RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3").unwrap();
        let mut it = OccurIter {
            it: set.iter().unwrap(),
            head: None,
            poisoned: None,
        };
        assert_eq!(poison(&mut it, OCCUR_ERR_PANIC), OCCUR_ERR_PANIC);
        for _ in 0..5 {
            assert_eq!(advance(&mut it), Err(OCCUR_ERR_PANIC));
        }
        let mut out = OccurInstance::default();
        // SAFETY: both pointers are valid for the call.
        assert_eq!(
            unsafe { occur_iter_next(&mut it, &mut out) },
            OCCUR_ERR_PANIC
        );
        assert_eq!(unsafe { occur_iter_end_reason(&it) }, OCCUR_ERR_PANIC);
        let mut buf = [0 as c_char; 64];
        let n = unsafe { occur_iter_next_string(&mut it, buf.as_mut_ptr(), buf.len()) };
        assert_eq!(n as isize as c_int, OCCUR_ERR_PANIC);
    }

    #[test]
    fn next_string_reports_a_caught_panic_as_its_own_code() {
        let caught = catch_unwind(|| -> Option<String> { panic!("boom") });
        let code = string_status(caught).unwrap_err();
        assert_eq!(code, OCCUR_ERR_PANIC);
        let ret = string_err(code);
        // Distinct from the end (0), from NULL, and from any real length.
        assert_ne!(ret, 0);
        assert_ne!(ret, string_err(OCCUR_ERR_NULL));
        assert!(ret > isize::MAX as usize);
        assert_eq!(ret as isize as c_int, OCCUR_ERR_PANIC);
        assert_eq!(string_status(Ok(None)), Ok(None));
    }
}
