// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Pull DTSTART, RRULE, EXDATE and RDATE out of an .ics file with the `ical`
//! crate (a dev-dependency, not an Occur feature) and expand each VEVENT.
//! Run: cargo run --example ics_expand -- examples/standup.ics
use std::{env, fs::File, io::BufReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).unwrap_or("examples/standup.ics".into());
    for cal in ical::IcalParser::new(BufReader::new(File::open(path)?)) {
        for event in cal?.events {
            let mut lines = Vec::new();
            for p in &event.properties {
                if !["DTSTART", "RRULE", "EXDATE", "RDATE"].contains(&p.name.as_str()) {
                    continue;
                }
                let params: String = (p.params.iter().flatten())
                    .map(|(k, v)| format!(";{k}={}", v.join(",")))
                    .collect();
                lines.push(format!(
                    "{}{params}:{}",
                    p.name,
                    p.value.as_deref().unwrap_or("")
                ));
            }
            for o in occur::sets::RecurrenceSet::parse(&lines.join("\n"))?
                .iter()?
                .take(20)
            {
                println!("{o}");
            }
        }
    }
    Ok(())
}
