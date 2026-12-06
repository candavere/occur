// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The jCal / xCal decoders never panic, and anything they accept
//! re-encodes to an equivalent rule (ADR-0042).
#![no_main]
use libfuzzer_sys::fuzz_target;
use occur::spec::codec::{jcal, xcal};

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(ical) = jcal::from_jcal(s) {
        let again = jcal::from_jcal(&jcal::to_jcal(&ical).unwrap()).unwrap();
        assert_eq!(
            occur::builder::Rule::parse(&again).unwrap(),
            occur::builder::Rule::parse(&ical).unwrap()
        );
    }
    if let Ok(ical) = xcal::from_xcal(s) {
        let again = xcal::from_xcal(&xcal::to_xcal(&ical).unwrap()).unwrap();
        assert_eq!(
            occur::builder::Rule::parse(&again).unwrap(),
            occur::builder::Rule::parse(&ical).unwrap()
        );
    }
});
