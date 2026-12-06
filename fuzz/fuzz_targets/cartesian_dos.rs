// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Huge BYxxx cartesian products finish within their step budget. Run
//! uninstrumented. See cartesian_dos_check.rs.
#![no_main]
use libfuzzer_sys::fuzz_target;

mod cartesian_dos_check;

fuzz_target!(|data: &[u8]| {
    let _ = cartesian_dos_check::check(data);
});
