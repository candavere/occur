<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# C: next to libical

The C ABI (`crates/occur-ffi`, ABI version 4) is **experimental and
unpublished** ([crates/occur-ffi/README.md](../../crates/occur-ffi/README.md)).
A program that already uses libical for parsing can keep doing so and hand
each event's rule and start to Occur as strings. The program below is
`examples/c/libical_migration.c`, inserted here by
`scripts/gen_readme_examples.py`; `scripts/c_smoke.sh` compiles it with
`-std=c99 -Wall -Wextra -Werror -pedantic` and runs it. The libical loop it
replaces is in its comment (libical itself is not needed to build it).

<!-- BEGIN GENERATED: c-libical -->
```c
/*
 * Migrating a libical recurrence loop to the Occur C ABI (end state, build
 * step 8). Built and run by scripts/c_smoke.sh; libical itself is not
 * needed (its code is shown in comments, from libical 3's public API).
 *
 * libical:
 *
 *   struct icalrecurrencetype recur =
 *       icalrecurrencetype_from_string("FREQ=MONTHLY;BYDAY=-1FR;COUNT=4");
 *   struct icaltimetype start = icaltime_from_string("20260130T170000");
 *   start.zone = icaltimezone_get_builtin_timezone("Europe/Berlin");
 *   icalrecur_iterator *ritr = icalrecur_iterator_new(recur, start);
 *   struct icaltimetype next;
 *   while (!icaltime_is_null_time(next = icalrecur_iterator_next(ritr)))
 *       printf("%s\n", icaltime_as_ical_string(next));
 *   icalrecur_iterator_free(ritr);
 *
 * Occur: the rule and DTSTART go in as strings (TZID in the DTSTART
 * value), the iterator gives RFC 3339 text or an OccurInstance with the
 * wall-clock fields, the UTC offset and a sortable key. Errors are status
 * codes with a one-line message, never a silently empty iterator. The
 * last-Friday rule and the Berlin zone are only an example.
 */
#include <stdio.h>
#include "occur.h"

int main(void) {
    OccurSet *set = NULL;
    if (occur_parse("FREQ=MONTHLY;BYDAY=-1FR;COUNT=4", "TZID=Europe/Berlin:20260130T170000",
                    NULL, &set) != OCCUR_OK) {
        fprintf(stderr, "occur: %s\n", occur_last_error_message());
        return 1;
    }
    OccurIter *it = NULL;
    if (occur_iter_new(set, &it) != OCCUR_OK) {
        occur_set_free(set);
        return 1;
    }
    OccurInstance next;
    int n = 0;
    while (occur_iter_next(it, &next) == OCCUR_SOME) {
        /* icaltime_as_ical_string gives 20260130T170000; the same fields: */
        printf("%04d%02d%02dT%02d%02d%02d (UTC%+03d:%02d)\n", next.year, next.month, next.day,
               next.hour, next.minute, next.second, next.offset_seconds / 3600,
               (next.offset_seconds % 3600) / 60);
        n++;
    }
    occur_iter_free(it);

    /* libical's icalrecur_iterator_set_start(ritr, t) to jump ahead is
     * occur_set_after (or occur_set_between for a window): */
    OccurInstance from, first_after;
    if (occur_parse_key("TZID=Europe/Berlin:20260301T000000", &from) != OCCUR_OK) return 1;
    int found = occur_set_after(set, from.key, 1, &first_after);
    if (found == OCCUR_SOME)
        printf("first on or after 2026-03-01: %04d-%02d-%02d\n", first_after.year,
               first_after.month, first_after.day);
    occur_set_free(set);
    return n == 4 && found == OCCUR_SOME ? 0 : 1;
}
```
<!-- END GENERATED: c-libical -->

What changes for the caller:

- The rule and DTSTART are strings; the zone is the DTSTART's `TZID`, an
  IANA name looked up in Occur's bundled tz database
  (`occur_tzdb_version()`).
- Errors are status codes with a one-line message
  (`occur_last_error_message()`) and the property, rule part and RFC
  section on request, never an iterator that is silently empty.
- `icalrecur_iterator_set_start` is `occur_set_after` (or
  `occur_set_between` for a window).
- A set can be shared by threads; the last error is per thread.

The function-by-function table is the
[libical migration guide](../migration/libical.md).
