// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Parsing arbitrary text never panics (ADR-0042).
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = occur::sets::RecurrenceSet::parse(s);
        let _ = occur::builder::Rule::parse(s);
    }
});
