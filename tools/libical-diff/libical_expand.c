/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/* ADR-0042: print the first N instances libical computes for a floating
 * DTSTART and an RRULE, one per line as YYYY-MM-DDTHH:MM:SS (or YYYY-MM-DD).
 * usage: libical_expand DTSTART RRULE N */
#include <libical/ical.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 4) { fprintf(stderr, "usage: %s DTSTART RRULE N\n", argv[0]); return 2; }
    struct icaltimetype start = icaltime_from_string(argv[1]);
    if (icaltime_is_null_time(start)) { fprintf(stderr, "bad DTSTART\n"); return 3; }
    icalerror_set_errors_are_fatal(0);
#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
    struct icalrecurrencetype *rec = icalrecurrencetype_new_from_string(argv[2]);
    if (!rec || rec->freq == ICAL_NO_RECURRENCE) {
        if (rec) icalrecurrencetype_unref(rec);
        fprintf(stderr, "bad RRULE\n");
        return 3;
    }
    icalrecur_iterator *it = icalrecur_iterator_new(rec, start);
#else
    struct icalrecurrencetype rec = icalrecurrencetype_from_string(argv[2]);
    if (rec.freq == ICAL_NO_RECURRENCE) { fprintf(stderr, "bad RRULE\n"); return 3; }
    icalrecur_iterator *it = icalrecur_iterator_new(rec, start);
#endif
    if (!it) {
#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
        icalrecurrencetype_unref(rec);
#endif
        fprintf(stderr, "iterator failed\n");
        return 3;
    }
    int n = atoi(argv[3]);
    for (int i = 0; i < n; i++) {
        struct icaltimetype t = icalrecur_iterator_next(it);
        if (icaltime_is_null_time(t)) break;
        if (t.is_date) printf("%04d-%02d-%02d\n", t.year, t.month, t.day);
        else printf("%04d-%02d-%02dT%02d:%02d:%02d\n", t.year, t.month, t.day, t.hour, t.minute, t.second);
    }
    icalrecur_iterator_free(it);
#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
    icalrecurrencetype_unref(rec);
#endif
    return 0;
}
