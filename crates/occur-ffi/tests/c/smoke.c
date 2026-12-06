/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/* The C quickstart as a program (ABI 4): Layer 1 parse, iterate, free.
 * Built and run by scripts/c_smoke.sh against the static and the shared
 * library; the full C suite is abi_test.c. */
#include <stdio.h>
#include "occur.h"

int main(void) {
    OccurSet *set = NULL;
    if (occur_parse("FREQ=DAILY;COUNT=5", "TZID=America/New_York:20250307T023000",
                    NULL, &set) != OCCUR_OK) {
        fprintf(stderr, "occur: %s\n", occur_last_error_message());
        return 1;
    }
    OccurIter *it = NULL;
    if (occur_iter_new(set, &it) != OCCUR_OK) return 1;
    char buf[128];
    int n = 0;
    size_t len;
    while ((len = occur_iter_next_string(it, buf, sizeof buf)) > 0) {
        if (OCCUR_STRING_ERR(len) != 0) return 1;
        printf("%s\n", buf);
        n++;
    }
    int end = occur_iter_end_reason(it);
    occur_iter_free(it);
    occur_set_free(set);
    if (occur_abi_version() != OCCUR_ABI_VERSION) return 1;
    return n == 5 && end == OCCUR_END_COUNT ? 0 : 1;
}
