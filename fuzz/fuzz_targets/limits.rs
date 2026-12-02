// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The uncapped differential (ADR-0061): cursor against oracle and
//! `nth_or_end` against iteration, with INTERVAL, the index and DTSTART
//! drawn from their whole ranges. See limits_check.rs.
#![no_main]
use libfuzzer_sys::fuzz_target;

mod limits_check;

fuzz_target!(|data: &[u8]| {
    let _ = limits_check::check(data);
});
