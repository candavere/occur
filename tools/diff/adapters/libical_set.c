/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/* tools/diff: libical's recurrence-set expansion for one case.
 * usage: libical_set TZID|UTC|- DTSTART RRULE N [R:VALUE ...] [X:VALUE ...]
 * TZID is a builtin libical zone name, UTC for a UTC DTSTART, - for floating.
 * Builds a VEVENT with DTSTART (with its TZID), RRULE, RDATE and EXDATE (a
 * value in a named zone converted to UTC by libical) and expands it with icalcomponent_foreach_recurrence, libical's own set
 * expansion (RDATE added, EXDATE removed). Prints up to N instance starts in
 * order, one per line: UNIX seconds, a space, the wall clock in the zone. */
#include <libical/ical.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Every start in the window is kept (the array grows), because libical
 * calls back RDATE values after the RRULE instances: a fixed cap dropped
 * the RDATEs of unbounded rules (three of the six seed-5 disagreements). */
static time_t *starts = NULL;
static size_t count = 0, cap = 0;

#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
/* libical 4 made the recurrence span passed to the callback const. */
#define ICAL_SPAN_ARG const struct icaltime_span *
#else
#define ICAL_SPAN_ARG struct icaltime_span *
#endif
static void collect(icalcomponent *c, ICAL_SPAN_ARG span, void *data) {
    (void)c; (void)data;
    if (count == cap) {
        cap = cap ? cap * 2 : 4096;
        starts = realloc(starts, cap * sizeof *starts);
        if (!starts) { fprintf(stderr, "out of memory\n"); exit(4); }
    }
    starts[count++] = span->start;
}

static int cmp(const void *a, const void *b) {
    time_t x = *(const time_t *)a, y = *(const time_t *)b;
    return (x > y) - (x < y);
}

int main(int argc, char **argv) {
    if (argc < 5) { fprintf(stderr, "usage\n"); return 2; }
    icalerror_set_errors_are_fatal(0);
    const char *tzid = argv[1];
    icaltimezone *zone = NULL;
    if (strcmp(tzid, "UTC") == 0) zone = icaltimezone_get_utc_timezone();
    else if (strcmp(tzid, "-") != 0) {
        zone = icaltimezone_get_builtin_timezone(tzid);
        if (!zone) { fprintf(stderr, "unknown zone %s\n", tzid); return 3; }
    }
    struct icaltimetype start = icaltime_from_string(argv[2]);
    if (icaltime_is_null_time(start)) { fprintf(stderr, "bad DTSTART\n"); return 3; }
    start = icaltime_set_timezone(&start, zone);
#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
    /* libical 4 returns a refcounted pointer where 3 returned a struct. */
    struct icalrecurrencetype *rec = icalrecurrencetype_new_from_string(argv[3]);
    if (!rec || rec->freq == ICAL_NO_RECURRENCE) {
        if (rec) icalrecurrencetype_unref(rec);
        fprintf(stderr, "bad RRULE\n");
        return 3;
    }
#else
    struct icalrecurrencetype rec = icalrecurrencetype_from_string(argv[3]);
    if (rec.freq == ICAL_NO_RECURRENCE) { fprintf(stderr, "bad RRULE\n"); return 3; }
#endif
    int n = atoi(argv[4]);
    icalcomponent *ev = icalcomponent_new_vevent();
    icalproperty *p = icalproperty_new_dtstart(start);
    if (zone && strcmp(tzid, "UTC") != 0) icalproperty_add_parameter(p, icalparameter_new_tzid(tzid));
    icalcomponent_add_property(ev, p);
    icalcomponent_add_property(ev, icalproperty_new_rrule(rec));
#if defined(ICAL_MAJOR_VERSION) && ICAL_MAJOR_VERSION >= 4
    icalrecurrencetype_unref(rec); /* icalproperty_new_rrule keeps its own copy */
#endif
    for (int i = 5; i < argc; i++) {
        struct icaltimetype t = icaltime_from_string(argv[i] + 2);
        if (icaltime_is_null_time(t)) { fprintf(stderr, "bad value %s\n", argv[i]); return 3; }
        t = icaltime_set_timezone(&t, zone);
        /* A value in a named zone is converted to UTC by libical itself
         * (icaltime_convert_to_zone): libical reads an RDATE or EXDATE
         * property built here as UTC regardless of its TZID parameter, so
         * the value is given in UTC instead. */
        int named = zone && strcmp(tzid, "UTC") != 0;
        if (named) t = icaltime_convert_to_zone(t, icaltimezone_get_utc_timezone());
        if (argv[i][0] == 'R') {
            struct icaldatetimeperiodtype dp;
            memset(&dp, 0, sizeof dp);
            dp.time = t;
            dp.period = icalperiodtype_null_period();
            p = icalproperty_new_rdate(dp);
        } else {
            p = icalproperty_new_exdate(t);
        }
        icalcomponent_add_property(ev, p);
    }
    /* The window is given in UTC (foreach_recurrence compares it with
     * each span as UNIX time) and starts one day before DTSTART. It starts
     * 40 days long and doubles until it holds N starts or reaches 60
     * years: the first N starts of a window that holds N are the first N
     * of the whole set, because RDATEs outside the window are later. A
     * fixed 60-year window made an unbounded HOURLY rule take over 120 s
     * in libical (Australia/Lord_Howe, seed 20261203). */
    struct icaltimetype from = start;
    if (zone) from = icaltime_convert_to_zone(start, icaltimezone_get_utc_timezone());
    else from = icaltime_set_timezone(&from, icaltimezone_get_utc_timezone());
    icaltime_adjust(&from, -1, 0, 0, 0);
    for (int days = 40;; days *= 2) {
        struct icaltimetype to = from;
        if (days >= 60 * 366) {
            to.year += 60;
        } else {
            icaltime_adjust(&to, days, 0, 0, 0);
        }
        count = 0;
        icalcomponent_foreach_recurrence(ev, from, to, collect, NULL);
        if (count >= (size_t)n || days >= 60 * 366) break;
    }
    qsort(starts, count, sizeof starts[0], cmp);
    for (size_t i = 0; i < count && i < (size_t)n; i++) {
        struct icaltimetype w = icaltime_from_timet_with_zone(starts[i], 0, zone ? zone : icaltimezone_get_utc_timezone());
        printf("%lld %04d%02d%02dT%02d%02d%02d\n", (long long)starts[i], w.year, w.month, w.day, w.hour, w.minute, w.second);
    }
    icalcomponent_free(ev);
    free(starts);
    return 0;
}
