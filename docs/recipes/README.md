<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Ecosystem recipes

Occur expands recurrences; it does not read calendar files. These pages
show how to pair it with the parser or time library you already use. Each
example is compiled or run by the test suite (the page says how).

| Recipe | Language | Pairs Occur with |
|---|---|---|
| [With a calendar parser](rust-calendar-parsers.md) | Rust | `ical` (moved instances), `icalendar`, `calcard` |
| [Expanding an .ics file](../ics-recipe.md) | Rust | `ical`, a whole file |
| [With icalendar](python-icalendar.md) | Python | the `icalendar` package |
| [With Temporal](js-temporal.md) | JavaScript | Temporal (`temporal-polyfill` in Node) |
| [Next to libical](c-libical.md) | C | a libical program |

Where Occur's answers differ from other libraries, and why, is
[Incompatibilities and FAQ](../incompatibilities.md). Moving code from
another recurrence library is covered by the migration guides:
[rrule crate](../migration/rust-rrule.md),
[python-dateutil](../migration/python-dateutil.md),
[rrule.js and rrule-temporal](../migration/rrule-js.md),
[libical](../migration/libical.md) and
[JSCalendar (RFC 8984)](../migration/rfc8984.md).
