/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/*
 * A small command-line front end over the C ABI, with the occur CLI's
 * list mode and exit statuses, so conformance/v1/adapters/occur_cli.py
 * can run the conformance suite through the C library (end state, build
 * step 8; scripts/c_smoke.sh):
 *
 *   occur_c_cli [--limit N] [--compat PRESET] [--step-budget N] < lines
 *
 * Reads content lines on stdin, prints up to N instances (0: all), one
 * per line. Exit status 0 success, 2 rejected input or options, 3 step
 * budget, 4 internal error.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "occur.h"

static int status_of(int code) {
    if (code == OCCUR_ERR_BUDGET) return 3;
    if (code == OCCUR_ERR_PANIC) return 4;
    return 2;
}

static int fail(int code) {
    fprintf(stderr, "occur: %s\n", occur_last_error_message());
    return status_of(code);
}

static char *read_all(FILE *f) {
    size_t cap = 4096, len = 0;
    char *buf = malloc(cap);
    if (!buf) return NULL;
    for (;;) {
        size_t n = fread(buf + len, 1, cap - len - 1, f);
        len += n;
        if (n == 0) break;
        if (len + 1 == cap) {
            char *grown = realloc(buf, cap * 2);
            if (!grown) { free(buf); return NULL; }
            buf = grown;
            cap *= 2;
        }
    }
    buf[len] = '\0';
    return buf;
}

int main(int argc, char **argv) {
    unsigned long long limit = 0, budget = 0;
    const char *compat = NULL;
    int i;
    for (i = 1; i < argc; i++) {
        if (i + 1 < argc && strcmp(argv[i], "--limit") == 0) {
            limit = strtoull(argv[++i], NULL, 10);
        } else if (i + 1 < argc && strcmp(argv[i], "--compat") == 0) {
            compat = argv[++i];
        } else if (i + 1 < argc && strcmp(argv[i], "--step-budget") == 0) {
            budget = strtoull(argv[++i], NULL, 10);
        } else {
            fprintf(stderr, "occur: unknown argument '%s'\n", argv[i]);
            return 2;
        }
    }
    OccurOptions *opts = occur_options_new();
    if (!opts) return 4;
    int rc = OCCUR_OK;
    if (compat) rc = occur_options_set_compat(opts, compat);
    if (rc == OCCUR_OK && budget) rc = occur_options_set_step_budget(opts, budget);
    if (rc != OCCUR_OK) { occur_options_free(opts); return fail(rc); }
    char *text = read_all(stdin);
    if (!text) { occur_options_free(opts); return 4; }
    OccurSet *set = NULL;
    rc = occur_set_parse(text, opts, &set);
    free(text);
    occur_options_free(opts);
    if (rc != OCCUR_OK) return fail(rc);
    OccurIter *it = NULL;
    rc = occur_iter_new(set, &it);
    if (rc != OCCUR_OK) { occur_set_free(set); return fail(rc); }
    char line[256];
    unsigned long long n = 0;
    int status = 0;
    while (limit == 0 || n < limit) {
        size_t len = occur_iter_next_string(it, line, sizeof line);
        if (OCCUR_STRING_ERR(len) != 0) { status = fail(OCCUR_STRING_ERR(len)); break; }
        if (len == 0) break;
        if (len >= sizeof line) { fprintf(stderr, "occur: instance text too long\n"); status = 4; break; }
        puts(line);
        n++;
    }
    occur_iter_free(it);
    occur_set_free(set);
    return status;
}
