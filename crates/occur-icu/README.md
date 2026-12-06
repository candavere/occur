<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# occur-icu

Non-Gregorian calendars for [Occur](https://github.com/candavere/occur)'s
RFC 7529 `RSCALE` support, through ICU4X (`icu_calendar` 2.4): Chinese,
Dangi, Hebrew, Ethiopic, Coptic, Persian, Indian, Buddhist, Japanese, ROC
and the tabular and Umm al-Qura Hijri calendars.

```rust
use occur::options::Options;
use occur::sets::RecurrenceSet;
use std::sync::Arc;

let opts = Options::default().with_calendars(Arc::new(occur_icu::IcuCalendars::new()));
let set = RecurrenceSet::parse_with(
    "DTSTART;VALUE=DATE:20260217\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;COUNT=3",
    &opts,
)?;
for day in set.iter()? {
    println!("{day}"); // Chinese New Year 2026, 2027, 2028
}
# Ok::<(), occur::Error>(())
```

Chinese and Dangi dates after 2100 are ICU4X's approximation, not
astronomical. The observational `islamic` and `islamic-rgsa` calendars have
no deterministic implementation and are rejected. See the main
[README](https://github.com/candavere/occur#readme).

Rust 1.88 or newer. Licensed under the Apache License, Version 2.0.
