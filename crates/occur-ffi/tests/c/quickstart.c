/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
#include <stdio.h>
#include "occur.h"

int main(void) {
    OccurSet *set = NULL;
    if (occur_parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000",
                    NULL, &set) != OCCUR_OK) {
        fprintf(stderr, "%s\n", occur_last_error_message());
        return 1;
    }
    OccurIter *it = NULL;
    occur_iter_new(set, &it);
    char buf[64];
    size_t n;
    while ((n = occur_iter_next_string(it, buf, sizeof buf)) > 0 && !OCCUR_STRING_ERR(n))
        printf("%s\n", buf);
    occur_iter_free(it);
    occur_set_free(set);
    return 0;
}
