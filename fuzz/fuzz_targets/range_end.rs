// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Expansion near the end of the supported range never panics and always
//! ends with a reason (ADR-0052). See range_end_check.rs.
#![no_main]
use libfuzzer_sys::fuzz_target;

mod range_end_check;

fuzz_target!(|data: &[u8]| {
    let _ = range_end_check::check(data);
});
