/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/*
 * The C test suite of the C ABI (ABI 4, end state build step 8). Built by
 * scripts/c_smoke.sh with -Wall -Wextra -Werror, linked once against the
 * static and once against the shared library, and run again under
 * AddressSanitizer + UndefinedBehaviorSanitizer and Valgrind when they
 * are available. Prints one line per failed check and a total.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "occur.h"
#ifndef _WIN32
#include <pthread.h>
#define OCCUR_TEST_THREADS 1
#endif

static int checks = 0, failed = 0;

#define CHECK(cond)                                                          \
    do {                                                                     \
        checks++;                                                            \
        if (!(cond)) {                                                       \
            failed++;                                                        \
            fprintf(stderr, "%s:%d: check failed: %s (last error: %s)\n",    \
                    __FILE__, __LINE__, #cond, occur_last_error_message());  \
        }                                                                    \
    } while (0)

static OccurSet *layer1(const char *rule, const char *start, const OccurOptions *o) {
    OccurSet *set = NULL;
    int rc = occur_parse(rule, start, o, &set);
    CHECK(rc == OCCUR_OK && set != NULL);
    return set;
}

static OccurSet *lines(const char *text, const OccurOptions *o) {
    OccurSet *set = NULL;
    int rc = occur_set_parse(text, o, &set);
    CHECK(rc == OCCUR_OK && set != NULL);
    return set;
}

/* Every instance of `set` into `out` (at most cap); returns the count. */
static int collect(const OccurSet *set, OccurInstance *out, int cap) {
    OccurIter *it = NULL;
    int n = 0;
    OccurInstance inst;
    if (occur_iter_new(set, &it) != OCCUR_OK) return -1;
    while (occur_iter_next(it, &inst) == OCCUR_SOME) {
        if (n < cap) out[n] = inst;
        n++;
    }
    occur_iter_free(it);
    return n;
}

static int same(const OccurInstance *a, const OccurInstance *b) {
    return a->key == b->key && a->kind == b->kind && a->offset_seconds == b->offset_seconds &&
           a->year == b->year && a->month == b->month && a->day == b->day &&
           a->hour == b->hour && a->minute == b->minute && a->second == b->second;
}

static void test_library_information(void) {
    CHECK(occur_abi_version() == OCCUR_ABI_VERSION);
    CHECK(OCCUR_ABI_VERSION == 4);
    CHECK(strlen(occur_tzdb_version()) >= 5);
    CHECK(occur_default_collection_limit() == 100000);
    CHECK(occur_default_step_budget() > 0);
    CHECK(OCCUR_OK == OCCUR_NONE);
    /* Negative codes are parenthesised: this must parse as subtraction. */
    CHECK(1-OCCUR_ERR_NULL == 2);
    CHECK(OCCUR_STRING_ERR((size_t)OCCUR_ERR_NULL) == OCCUR_ERR_NULL);
    CHECK(OCCUR_STRING_ERR((size_t)42) == 0);
}

static void test_layer1(void) {
    static const char *want[] = {"2026-01-05T09:00:00", "2026-01-07T09:00:00",
                                 "2026-01-12T09:00:00", "2026-01-14T09:00:00"};
    OccurSet *set = layer1("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "20260105T090000", NULL);
    OccurIter *it = NULL;
    char buf[64];
    int n = 0;
    size_t len;
    CHECK(occur_iter_new(set, &it) == OCCUR_OK);
    while ((len = occur_iter_next_string(it, buf, sizeof buf)) > 0) {
        CHECK(OCCUR_STRING_ERR(len) == 0);
        CHECK(n < 4 && strcmp(buf, want[n]) == 0);
        n++;
    }
    CHECK(n == 4);
    CHECK(occur_iter_end_reason(it) == OCCUR_END_COUNT);
    occur_iter_free(it);
    occur_set_free(set);

    /* DTSTART is required: NULL is an error, never a default. */
    set = (OccurSet *)&n; /* garbage that must be reset */
    CHECK(occur_parse("FREQ=DAILY", NULL, NULL, &set) == OCCUR_ERR_NULL);
    CHECK(set == NULL);
    CHECK(strstr(occur_last_error_message(), "DTSTART is required") != NULL);
    CHECK(occur_parse("FREQ=DAILY", "", NULL, &set) == OCCUR_ERR_LIBRARY);
    CHECK(strcmp(occur_last_error_kind(), "value") == 0);
    CHECK(occur_parse(NULL, "20260105T090000", NULL, &set) == OCCUR_ERR_NULL);
    CHECK(occur_parse("FREQ=DAILY", "20260105T090000", NULL, NULL) == OCCUR_ERR_NULL);
}

static void test_errors(void) {
    OccurSet *set = NULL;
    occur_last_error_clear();
    CHECK(occur_last_error_code() == OCCUR_OK);
    CHECK(strcmp(occur_last_error_message(), "") == 0);
    CHECK(occur_last_error_property() == NULL);
    CHECK(occur_parse("FREQ=DAILY;;COUNT=3", "20260105T090000", NULL, &set) == OCCUR_ERR_LIBRARY);
    CHECK(set == NULL);
    CHECK(occur_last_error_code() == OCCUR_ERR_LIBRARY);
    CHECK(strcmp(occur_last_error_kind(), "rule") == 0);
    CHECK(strcmp(occur_last_error_message(),
                 "invalid RRULE: empty part (two semicolons in a row?)") == 0);
    CHECK(strchr(occur_last_error_message(), '\n') == NULL);
    CHECK(occur_last_error_property() && strcmp(occur_last_error_property(), "RRULE") == 0);
    CHECK(occur_last_error_position() == 2);
    CHECK(occur_last_error_rfc() && strncmp(occur_last_error_rfc(), "RFC 5545", 8) == 0);
    CHECK(strlen(occur_last_error_detail()) > 0);
    CHECK(occur_set_parse("RRULE:FREQ=DAILY", NULL, &set) == OCCUR_ERR_LIBRARY);
    CHECK(strstr(occur_last_error_message(), "DTSTART") != NULL);
    CHECK(occur_set_parse("\xff", NULL, &set) == OCCUR_ERR_USAGE);
    CHECK(occur_set_parse(NULL, NULL, &set) == OCCUR_ERR_NULL);
    CHECK(strcmp(occur_last_error_kind(), "usage") == 0);
}

static void test_options(void) {
    OccurOptions *o = occur_options_new();
    OccurInstance v[8];
    OccurSet *set;
    int n;
    CHECK(o != NULL);
    CHECK(occur_options_set_compat(o, "nope") == OCCUR_ERR_USAGE);
    CHECK(strcmp(occur_last_error_kind(), "usage") == 0);
    CHECK(occur_options_set_gap(o, "nope") == OCCUR_ERR_USAGE);
    CHECK(occur_options_set_compat(o, NULL) == OCCUR_ERR_NULL);
    CHECK(occur_options_set_compat(NULL, "strict") == OCCUR_ERR_NULL);
    CHECK(occur_options_set_gap(o, "skip") == OCCUR_OK);
    CHECK(occur_options_set_compat(o, "dateutil") == OCCUR_OK);
    CHECK(occur_options_set_ignore_unknown(o, 1) == OCCUR_OK);
    CHECK(occur_options_set_limit(o, 1000) == OCCUR_OK);
    CHECK(occur_options_set_step_budget(o, 1000000) == OCCUR_OK);
    /* Skip drops 2025-03-09 02:30 New York (in the DST gap); it does not
     * count against COUNT. */
    set = lines("DTSTART;TZID=America/New_York:20250307T023000\nX-FOO:1\n"
                "RRULE:FREQ=DAILY;COUNT=5", o);
    n = collect(set, v, 8);
    CHECK(n == 5 && v[2].day == 10);
    occur_set_free(set);
    set = layer1("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000", o);
    occur_options_free(o); /* copied: freeing first is fine */
    n = collect(set, v, 8);
    CHECK(n == 5 && v[2].day == 10);
    occur_set_free(set);
    /* The default shifts the gap instance to 03:30 EDT (ADR-0005). */
    set = layer1("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000", NULL);
    n = collect(set, v, 8);
    CHECK(n == 5 && v[2].day == 9 && v[2].hour == 3 && v[2].minute == 30);
    CHECK(v[2].offset_seconds == -4 * 3600 && v[0].offset_seconds == -5 * 3600);
    CHECK(v[0].kind == OCCUR_ZONED);
    occur_set_free(set);
}

static void test_budget_and_limit(void) {
    OccurOptions *o = occur_options_new();
    OccurInstance inst, start;
    OccurSet *set;
    int64_t lo, n;
    CHECK(occur_options_set_step_budget(o, 5) == OCCUR_OK);
    set = layer1("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "20260105T090000", o);
    CHECK(occur_set_nth(set, 3, &inst) == OCCUR_ERR_BUDGET);
    CHECK(strcmp(occur_last_error_kind(), "step-budget-exceeded") == 0);
    occur_set_free(set);
    occur_options_free(o);

    o = occur_options_new();
    CHECK(occur_options_set_limit(o, 3) == OCCUR_OK);
    set = layer1("FREQ=DAILY", "20260105T090000Z", o);
    occur_options_free(o);
    CHECK(occur_parse_key("20260105T090000Z", &start) == OCCUR_OK);
    lo = start.key;
    CHECK(occur_set_between(set, lo, lo + 3 * 86400, NULL, 0) == 3);
    CHECK(occur_set_between(set, lo, lo + 4 * 86400, NULL, 0) == OCCUR_ERR_LIMIT);
    CHECK(strcmp(occur_last_error_kind(), "limit-exceeded") == 0);
    CHECK(strstr(occur_last_error_message(), "more than 3") != NULL);
    CHECK(occur_set_between_instances(set, lo, lo + 4 * 86400, NULL, 0) == OCCUR_ERR_LIMIT);
    occur_set_free(set);

    /* The default collection limit applies with no options. */
    set = layer1("FREQ=SECONDLY", "20260105T000000Z", NULL);
    CHECK(occur_set_dtstart(set, &start) == OCCUR_OK);
    n = (int64_t)occur_default_collection_limit();
    CHECK(occur_set_between(set, start.key, start.key + n, NULL, 0) == n);
    CHECK(occur_set_between(set, start.key, start.key + n + 1, NULL, 0) == OCCUR_ERR_LIMIT);
    occur_set_free(set);
}

static void test_reverse(void) {
    OccurSet *set = layer1("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000", NULL);
    OccurInstance fwd[8], inst;
    OccurIter *it = NULL;
    int n = collect(set, fwd, 8), i = 0, ok = 1;
    CHECK(occur_set_iter_rev(set, &it) == OCCUR_OK);
    occur_set_free(set); /* the iterator owns what it needs */
    while (occur_iter_next(it, &inst) == OCCUR_SOME) {
        if (i >= n || !same(&inst, &fwd[n - 1 - i])) ok = 0;
        i++;
    }
    CHECK(ok && i == n);
    CHECK(occur_iter_end_reason(it) == OCCUR_END_EXHAUSTED);
    occur_iter_free(it);
    set = layer1("FREQ=DAILY", "20260105T090000", NULL);
    it = (OccurIter *)&n;
    CHECK(occur_set_iter_rev(set, &it) == OCCUR_ERR_LIBRARY);
    CHECK(it == NULL);
    CHECK(strcmp(occur_last_error_kind(), "unbounded") == 0);
    occur_set_free(set);
}

static void test_overrides(void) {
    OccurSet *set = layer1("FREQ=DAILY;COUNT=3", "20260105T090000", NULL);
    OccurInstance v[4], lo, again[4];
    OccurInstancePair pairs[4];
    int n;
    CHECK(occur_set_add_override(set, "20260106T090000", "20260106T150000", 0) == OCCUR_OK);
    CHECK(occur_set_add_override(set, "20260107T090000", NULL, 0) == OCCUR_OK);
    n = collect(set, v, 4);
    CHECK(n == 2 && v[1].day == 6 && v[1].hour == 15);
    CHECK(occur_parse_key("20260105T000000", &lo) == OCCUR_OK);
    CHECK(occur_set_between_instances(set, lo.key, lo.key + 5 * 86400, pairs, 4) == 2);
    CHECK(same(&pairs[1].start, &v[1]));
    CHECK(pairs[1].recurrence_id.hour == 9 && pairs[1].recurrence_id.day == 6);
    CHECK(same(&pairs[0].start, &pairs[0].recurrence_id));
    /* A bad override leaves the set unchanged. */
    CHECK(occur_set_add_override(set, "TZID=Europe/Berlin:20260106T090000", NULL, 0) ==
          OCCUR_ERR_LIBRARY);
    CHECK(collect(set, again, 4) == 2 && same(&again[1], &v[1]));
    CHECK(occur_set_add_override(set, NULL, NULL, 0) == OCCUR_ERR_NULL);
    CHECK(occur_set_add_override(NULL, "20260106T090000", NULL, 0) == OCCUR_ERR_NULL);
    occur_set_free(set);
}

static void test_queries(void) {
    OccurSet *set = layer1("FREQ=DAILY;COUNT=5", "VALUE=DATE:20260105", NULL);
    OccurInstance k, o, kept, v[8], out[2];
    int end = -1;
    CHECK(occur_parse_key("VALUE=DATE:20260107", &k) == OCCUR_OK);
    CHECK(k.kind == OCCUR_DATE);
    CHECK(occur_set_after(set, k.key, 0, &o) == OCCUR_SOME && o.day == 8);
    CHECK(occur_set_after(set, k.key, 1, &o) == OCCUR_SOME && o.day == 7);
    CHECK(occur_set_before(set, k.key, 0, &o) == OCCUR_SOME && o.day == 6);
    CHECK(occur_set_before(set, k.key, 1, &o) == OCCUR_SOME && o.day == 7);
    kept = o;
    CHECK(occur_set_after(set, k.key + 10 * 86400, 0, &o) == OCCUR_NONE && same(&o, &kept));
    CHECK(occur_set_after(set, k.key, 0, NULL) == OCCUR_ERR_NULL);
    CHECK(occur_parse_key("not a date", &k) == OCCUR_ERR_LIBRARY);
    CHECK(occur_parse_key(NULL, &k) == OCCUR_ERR_NULL);
    CHECK(collect(set, v, 8) == 5);
    CHECK(occur_set_contains(set, v[3].key) == OCCUR_SOME);
    CHECK(occur_set_contains(set, v[3].key + 1) == OCCUR_NONE);
    CHECK(occur_set_contains(NULL, 0) == OCCUR_ERR_NULL);
    CHECK(occur_set_nth(set, 4, &o) == OCCUR_SOME && same(&o, &v[4]));
    CHECK(occur_set_nth(set, 5, &o) == OCCUR_NONE);
    CHECK(occur_set_nth(set, 0, NULL) == OCCUR_ERR_NULL);
    CHECK(occur_set_nth_or_end(set, 9, &o, &end) == OCCUR_NONE && end == OCCUR_END_COUNT);
    CHECK(occur_set_nth_or_end(set, 9, &o, NULL) == OCCUR_ERR_NULL);
    /* between: count with NULL/0, then cap smaller than the count. */
    CHECK(occur_set_between(set, v[0].key, v[4].key + 1, NULL, 0) == 5);
    CHECK(occur_set_between(set, v[0].key, v[4].key, NULL, 4) == OCCUR_ERR_NULL);
    CHECK(occur_set_between(set, v[0].key, v[4].key + 1, out, 2) == 5);
    CHECK(same(&out[0], &v[0]) && same(&out[1], &v[1]));
    occur_set_free(set);

    set = lines("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;UNTIL=20260103T090000", NULL);
    CHECK(occur_set_nth_or_end(set, 7, &o, &end) == OCCUR_NONE && end == OCCUR_END_UNTIL);
    occur_set_free(set);
    /* Huge indexes are the range end, never an error or a wrap. */
    set = lines("DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE", NULL);
    CHECK(occur_set_nth_or_end(set, UINT64_MAX, &o, &end) == OCCUR_NONE && end == OCCUR_END_RANGE);
    occur_set_free(set);
    set = lines("DTSTART:99991230T000000\nRRULE:FREQ=DAILY", NULL);
    CHECK(collect(set, v, 8) == 2);
    CHECK(occur_set_nth_or_end(set, 2, &o, &end) == OCCUR_NONE && end == OCCUR_END_RANGE);
    {
        OccurIter *it = NULL;
        CHECK(occur_iter_new(set, &it) == OCCUR_OK);
        while (occur_iter_next(it, &o) == OCCUR_SOME) {}
        CHECK(occur_iter_end_reason(it) == OCCUR_END_RANGE);
        occur_iter_free(it);
    }
    occur_set_free(set);
}

static void test_strings(void) {
    char *s = NULL, *ics = NULL;
    OccurSet *set, *again;
    OccurInstance a[8], b[8];
    int i, n;
    CHECK(occur_rule_to_text("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", &s) == OCCUR_OK);
    CHECK(s != NULL && strlen(s) > 0);
    occur_string_free(s);
    s = (char *)&n;
    CHECK(occur_rule_to_text("FREQ=NOPE", &s) == OCCUR_ERR_LIBRARY);
    CHECK(s == NULL);
    CHECK(occur_rule_to_text("FREQ=DAILY", NULL) == OCCUR_ERR_NULL);
    set = layer1("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000", NULL);
    CHECK(occur_set_to_ics(set, &ics) == OCCUR_OK);
    CHECK(ics && strncmp(ics, "DTSTART;TZID=America/New_York:20250307T023000", 45) == 0);
    again = lines(ics, NULL);
    occur_string_free(ics);
    n = collect(set, a, 8);
    CHECK(collect(again, b, 8) == n);
    for (i = 0; i < n; i++) CHECK(same(&a[i], &b[i]));
    occur_set_free(again);

    /* occur_iter_next_string: size first, truncate, NULL. */
    {
        OccurIter *it = NULL;
        char buf[64], small[5];
        size_t len;
        int rest = 0;
        const char *first = "2025-03-07T02:30:00-05:00[America/New_York]";
        CHECK(occur_iter_new(set, &it) == OCCUR_OK);
        len = occur_iter_next_string(it, NULL, 0);
        CHECK(len == strlen(first));
        CHECK(occur_iter_next_string(it, buf, sizeof buf) == len && strcmp(buf, first) == 0);
        CHECK(occur_iter_next_string(it, small, sizeof small) == len);
        CHECK(strcmp(small, "2025") == 0);
        while (occur_iter_next_string(it, buf, sizeof buf) > 0) rest++;
        CHECK(rest == 3);
        CHECK(occur_iter_next_string(it, NULL, 0) == 0);
        CHECK(OCCUR_STRING_ERR(occur_iter_next_string(NULL, buf, sizeof buf)) == OCCUR_ERR_NULL);
        occur_iter_free(it);
    }
    occur_set_free(set);
}

static void test_null_handling(void) {
    OccurSet *set = layer1("FREQ=DAILY;COUNT=5", "20260105T090000", NULL);
    OccurInstance want[8], got[8], inst;
    OccurIter *it = NULL;
    int n = collect(set, want, 8), m = 0, i;
    CHECK(occur_iter_new(set, NULL) == OCCUR_ERR_NULL);
    it = (OccurIter *)&n;
    CHECK(occur_iter_new(NULL, &it) == OCCUR_ERR_NULL);
    CHECK(it == NULL);
    CHECK(occur_iter_new(set, &it) == OCCUR_OK);
    /* A NULL out is an error and does not consume an instance. */
    CHECK(occur_iter_next(it, NULL) == OCCUR_ERR_NULL);
    CHECK(occur_iter_next(it, NULL) == OCCUR_ERR_NULL);
    while (occur_iter_next(it, &inst) == OCCUR_SOME) {
        if (m < 8) got[m] = inst;
        m++;
    }
    CHECK(m == n);
    for (i = 0; i < n && i < m; i++) CHECK(same(&got[i], &want[i]));
    CHECK(occur_iter_next(it, &inst) == OCCUR_NONE);
    CHECK(occur_iter_next(NULL, &inst) == OCCUR_ERR_NULL);
    CHECK(occur_iter_end_reason(NULL) == OCCUR_ERR_NULL);
    occur_iter_free(it);
    occur_set_free(set);
    occur_set_free(NULL);
    occur_iter_free(NULL);
    occur_options_free(NULL);
    occur_string_free(NULL);
}

#ifdef OCCUR_TEST_THREADS
struct shared {
    const OccurSet *set;
    OccurInstance want[8];
    int n;
    int ok;
};

static void *reader(void *arg) {
    struct shared *s = arg;
    OccurInstance got[8];
    int k, i;
    for (k = 0; k < 50; k++) {
        if (collect(s->set, got, 8) != s->n) { s->ok = 0; return NULL; }
        for (i = 0; i < s->n; i++)
            if (!same(&got[i], &s->want[i])) s->ok = 0;
    }
    return NULL;
}

static void *other_thread_error(void *arg) {
    *(int *)arg = occur_last_error_code();
    return NULL;
}

static void test_threads(void) {
    struct shared s[4];
    pthread_t t[4];
    int i, seen = -99;
    OccurSet *set = layer1("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000", NULL);
    for (i = 0; i < 4; i++) {
        s[i].set = set;
        s[i].n = collect(set, s[i].want, 8);
        s[i].ok = 1;
        CHECK(pthread_create(&t[i], NULL, reader, &s[i]) == 0);
    }
    for (i = 0; i < 4; i++) {
        pthread_join(t[i], NULL);
        CHECK(s[i].ok);
    }
    occur_set_free(set);
    /* The last error is per thread. */
    CHECK(occur_set_parse("RRULE:FREQ=DAILY", NULL, &set) == OCCUR_ERR_LIBRARY);
    CHECK(pthread_create(&t[0], NULL, other_thread_error, &seen) == 0);
    pthread_join(t[0], NULL);
    CHECK(seen == OCCUR_OK);
    CHECK(occur_last_error_code() == OCCUR_ERR_LIBRARY);
}
#endif

int main(void) {
    test_library_information();
    test_layer1();
    test_errors();
    test_options();
    test_budget_and_limit();
    test_reverse();
    test_overrides();
    test_queries();
    test_strings();
    test_null_handling();
#ifdef OCCUR_TEST_THREADS
    test_threads();
#endif
    printf("C ABI tests: %d checks, %d failed\n", checks, failed);
    return failed == 0 ? 0 : 1;
}
