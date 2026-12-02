/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/* Built and run by scripts/c_smoke.sh against the static library. */
#include <stdio.h>
#include <string.h>
#include "occur.h"

int main(void) {
    char err[256] = {0};
    OccurSet *set = occur_set_parse(
        "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5", 0, err, sizeof err);
    if (!set) { fprintf(stderr, "parse: %s\n", err); return 1; }
    OccurIter *it = NULL;
    if (occur_iter_new(set, &it) != OCCUR_NONE || !it) { fprintf(stderr, "iter_new failed\n"); return 1; }
    char buf[128];
    int n = 0;
    size_t len;
    while ((len = occur_iter_next_string(it, buf, sizeof buf)) > 0) {
        if (OCCUR_STRING_ERR(len) != 0) { fprintf(stderr, "next_string: %d\n", OCCUR_STRING_ERR(len)); return 1; }
        printf("%s\n", buf);
        n++;
    }
    /* A NULL iterator is an error, distinct from the end (0). */
    /* ABI 3: the end reason of a COUNT rule is COUNT. */
    if (occur_iter_end_reason(it) != OCCUR_END_COUNT) { fprintf(stderr, "end reason\n"); return 1; }
    if (occur_iter_end_reason(NULL) != OCCUR_ERR_NULL) return 1;
    if (OCCUR_STRING_ERR(occur_iter_next_string(NULL, buf, sizeof buf)) != OCCUR_ERR_NULL) return 1;
    /* A NULL out pointer is an error and must not consume anything. */
    if (occur_iter_next(it, NULL) != OCCUR_ERR_NULL) return 1;
    occur_iter_free(it);
    OccurInstance third;
    if (occur_set_nth(set, 99, &third) != OCCUR_NONE) return 1;
    if (occur_set_nth(set, 2, NULL) != OCCUR_ERR_NULL) return 1;
    int end = OCCUR_END_NOT_YET;
    if (occur_set_nth_or_end(set, 99, &third, &end) != OCCUR_NONE || end != OCCUR_END_COUNT) return 1;
    if (occur_set_nth(set, 2, &third) != OCCUR_SOME || third.hour != 3 || third.minute != 30 || third.offset_seconds != -14400) {
        fprintf(stderr, "unexpected third instance\n");
        return 1;
    }
    occur_set_free(set);
    /* ABI 3: an unbounded rule ends at the supported range, reported as such. */
    set = occur_set_parse("DTSTART:99991230T000000\nRRULE:FREQ=DAILY", 0, err, sizeof err);
    if (!set) { fprintf(stderr, "parse: %s\n", err); return 1; }
    if (occur_iter_new(set, &it) != OCCUR_NONE) return 1;
    OccurInstance inst;
    int m = 0;
    while (occur_iter_next(it, &inst) == OCCUR_SOME) m++;
    if (m != 2 || occur_iter_end_reason(it) != OCCUR_END_RANGE) { fprintf(stderr, "range end\n"); return 1; }
    occur_iter_free(it);
    if (occur_set_nth_or_end(set, 5, &inst, &end) != OCCUR_NONE || end != OCCUR_END_RANGE) return 1;
    occur_set_free(set);
    if (strlen(occur_tzdb_version()) < 5) return 1;
    if (occur_abi_version() != OCCUR_ABI_VERSION || n != 5) return 1;
    return 0;
}
