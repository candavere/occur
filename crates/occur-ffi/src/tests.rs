// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Unit tests of the C ABI's internals: the paths the public calls cannot
//! provoke (a caught panic, a poisoned iterator) and the error table.

use super::*;
use std::ptr::null_mut;

fn daily3() -> Set {
    Set::parse(
        "DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3",
        &BindingOptions::new(),
    )
    .unwrap()
}

#[test]
fn status_codes_are_distinct() {
    let codes = [
        OCCUR_SOME,
        OCCUR_NONE,
        OCCUR_ERR_NULL,
        OCCUR_ERR_LIBRARY,
        OCCUR_ERR_PANIC,
        OCCUR_ERR_BUDGET,
        OCCUR_ERR_LIMIT,
        OCCUR_ERR_USAGE,
    ];
    for (i, a) in codes.iter().enumerate() {
        assert!(codes[i + 1..].iter().all(|b| a != b));
    }
    assert_eq!(OCCUR_OK, OCCUR_NONE);
    assert!(codes[2..].iter().all(|c| *c < 0));
}

#[test]
fn error_kinds_map_to_codes() {
    assert_eq!(code_of(ErrorKind::StepBudgetExceeded), OCCUR_ERR_BUDGET);
    assert_eq!(code_of(ErrorKind::LimitExceeded), OCCUR_ERR_LIMIT);
    assert_eq!(code_of(ErrorKind::Usage), OCCUR_ERR_USAGE);
    for k in [
        ErrorKind::Rule,
        ErrorKind::Value,
        ErrorKind::Unsupported,
        ErrorKind::Unbounded,
        ErrorKind::OutOfRange,
    ] {
        assert_eq!(code_of(k), OCCUR_ERR_LIBRARY);
    }
}

#[test]
fn end_codes_are_distinct_and_positive() {
    let names = ["exhausted", "count", "until", "range-end", "empty-span"];
    let mut codes: Vec<c_int> = names.iter().map(|n| end_code(n)).collect();
    codes.push(OCCUR_END_BEYOND_COUNT);
    for (i, a) in codes.iter().enumerate() {
        assert!(*a > OCCUR_END_NOT_YET);
        assert!(codes[i + 1..].iter().all(|b| a != b));
    }
}

#[test]
fn a_caught_panic_is_its_own_code_and_the_last_error() {
    occur_last_error_clear();
    let r: Result<u8, c_int> = guard(|| panic!("boom"));
    assert_eq!(r, Err(OCCUR_ERR_PANIC));
    assert_eq!(occur_last_error_code(), OCCUR_ERR_PANIC);
    let kind = unsafe { CStr::from_ptr(occur_last_error_kind()) };
    assert_eq!(kind.to_str().unwrap(), "internal");
    assert_eq!(guard(|| Ok::<u8, c_int>(7)), Ok(7));
}

#[test]
fn a_poisoned_iterator_keeps_returning_its_error() {
    // ADR-0057: after an error the iterator never reports the end.
    let mut it = OccurIter::new(Dir::Forward(Box::new(daily3().iter().unwrap())));
    assert_eq!(poison(&mut it, OCCUR_ERR_PANIC), OCCUR_ERR_PANIC);
    for _ in 0..5 {
        assert_eq!(advance(&mut it), Err(OCCUR_ERR_PANIC));
    }
    let mut out = OccurInstance::default();
    // SAFETY: both pointers are valid for the calls.
    unsafe {
        assert_eq!(occur_iter_next(&mut it, &mut out), OCCUR_ERR_PANIC);
        assert_eq!(occur_iter_end_reason(&it), OCCUR_ERR_PANIC);
        let mut buf = [0 as c_char; 64];
        let n = occur_iter_next_string(&mut it, buf.as_mut_ptr(), buf.len());
        assert_eq!(n as isize as c_int, OCCUR_ERR_PANIC);
    }
}

#[test]
fn string_error_returns_are_never_lengths() {
    for code in [OCCUR_ERR_NULL, OCCUR_ERR_PANIC] {
        let ret = string_err(code);
        assert_ne!(ret, 0);
        assert!(ret > isize::MAX as usize);
        assert_eq!(ret as isize as c_int, code);
    }
}

#[test]
fn reverse_iterators_end_exhausted() {
    let mut it = OccurIter::new(Dir::Reverse(daily3().iter_rev().unwrap()));
    assert_eq!(it.end_code(), OCCUR_END_NOT_YET);
    let days: Vec<u8> = std::iter::from_fn(|| it.take()).map(|v| v.day).collect();
    assert_eq!(days, [3, 2, 1]);
    assert_eq!(it.end_code(), OCCUR_END_EXHAUSTED);
    // A peeked instance means not ended yet.
    let mut f = OccurIter::new(Dir::Forward(Box::new(daily3().iter().unwrap())));
    assert!(f.peek().is_some());
    assert_eq!(f.end_code(), OCCUR_END_NOT_YET);
    while f.take().is_some() {}
    assert_eq!(f.end_code(), OCCUR_END_COUNT);
}

#[test]
fn interior_nul_in_a_message_is_replaced() {
    assert_eq!(c_string("a\0b").to_str().unwrap(), "a\u{fffd}b");
}

#[test]
fn handles_follow_the_documented_thread_rules() {
    fn send_sync<T: Send + Sync>() {}
    fn send<T: Send>() {}
    send_sync::<OccurSet>();
    send_sync::<OccurOptions>();
    send::<OccurIter>();
}

#[test]
fn library_errors_carry_kind_message_and_details() {
    let mut set = null_mut();
    let rule = c"FREQ=DAILY;BYDAY=XX";
    let start = c"20260105T090000";
    // SAFETY: valid C strings and out pointer.
    let rc = unsafe { occur_parse(rule.as_ptr(), start.as_ptr(), std::ptr::null(), &mut set) };
    assert_eq!(rc, OCCUR_ERR_LIBRARY);
    assert!(set.is_null());
    assert_eq!(occur_last_error_code(), OCCUR_ERR_LIBRARY);
    // SAFETY: the getters return valid C strings.
    let (kind, msg, detail) = unsafe {
        (
            CStr::from_ptr(occur_last_error_kind()).to_str().unwrap(),
            CStr::from_ptr(occur_last_error_message()).to_str().unwrap(),
            CStr::from_ptr(occur_last_error_detail()).to_str().unwrap(),
        )
    };
    assert_eq!(kind, "rule");
    assert!(!msg.contains('\n') && !msg.is_empty(), "{msg}");
    assert!(!detail.is_empty());
    occur_last_error_clear();
    assert_eq!(occur_last_error_code(), OCCUR_OK);
    // SAFETY: the getter returns a valid C string.
    assert!(unsafe { CStr::from_ptr(occur_last_error_message()) }.is_empty());
    assert!(occur_last_error_property().is_null());
}
