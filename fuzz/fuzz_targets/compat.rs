// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Compatibility policies (end state, build step 4): every `Compat` preset
//! and every single opt-in policy on one input. See compat_check.rs.
#![no_main]
use libfuzzer_sys::fuzz_target;

mod compat_check;

fuzz_target!(|data: &[u8]| {
    let _ = compat_check::check(data);
});
