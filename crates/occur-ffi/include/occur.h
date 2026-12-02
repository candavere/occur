/* SPDX-License-Identifier: Apache-2.0 */
/* Copyright (C) 2026 Deep Mehta */
/*
 * Occur C ABI (ADR-0041). Licensed under Apache-2.0 (ADR-0022).
 *
 * Strings are NUL-terminated UTF-8. Every OccurSet / OccurIter returned
 * must be freed with the matching *_free function. Functions never retain
 * pointers passed in.
 */
#ifndef OCCUR_H
#define OCCUR_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define OCCUR_ABI_VERSION 3

/* Status codes (ABI 2, ADR-0041). Status-returning functions never use the
 * same value for "nothing to report" and for an error. */
#define OCCUR_SOME 1          /* an instance was produced */
#define OCCUR_NONE 0          /* success, nothing to report (end, no n-th, not an instance) */
#define OCCUR_ERR_NULL (-1)   /* a required pointer was NULL; nothing was consumed */
#define OCCUR_ERR_LIBRARY (-2) /* the library reported an error */
#define OCCUR_ERR_PANIC (-3)  /* internal error caught at the boundary (a bug) */

/* End reasons (ABI 3, ADR-0057), from occur_iter_end_reason and
 * occur_set_nth_or_end. */
#define OCCUR_END_NOT_YET 0    /* the iterator has not ended yet */
#define OCCUR_END_EXHAUSTED 1  /* every member was produced */
#define OCCUR_END_COUNT 2      /* COUNT was reached */
#define OCCUR_END_UNTIL 3      /* UNTIL was passed */
#define OCCUR_END_RANGE 4      /* the next member would be past the supported range */
#define OCCUR_END_EMPTY_SPAN 5 /* no later period can produce an instance */

typedef struct OccurSet OccurSet;
typedef struct OccurIter OccurIter;

enum OccurKind { OCCUR_DATE = 0, OCCUR_FLOATING = 1, OCCUR_UTC = 2, OCCUR_ZONED = 3 };

/* One instance. `key` orders instances: Unix seconds for UTC and zoned
 * values, civil seconds since 1970-01-01 for DATE and floating values.
 * The local fields are the wall-clock time (after any DST gap shift);
 * `offset_seconds` is meaningful only for OCCUR_UTC / OCCUR_ZONED. */
typedef struct OccurInstance {
    int64_t key;
    int32_t kind;
    int32_t offset_seconds;
    int32_t year;
    int32_t month;
    int32_t day;
    int32_t hour;
    int32_t minute;
    int32_t second;
} OccurInstance;

uint32_t occur_abi_version(void);
/* The IANA tzdb version bundled into the library ("2026f"). Static; do not
 * free. Results for zoned values are deterministic for a given library
 * version and this tzdb. */
const char *occur_tzdb_version(void);

/* Parse content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE). RSCALE
 * calendars are provided by ICU4X. gap_skip = 0 uses the default Shift
 * DST-gap policy; 1 uses Skip. On error returns NULL and writes a message
 * into err (if err_len > 0). */
OccurSet *occur_set_parse(const char *text, int gap_skip, char *err, size_t err_len);
void occur_set_free(OccurSet *set);

/* Creates an iterator in *out. Returns OCCUR_NONE on success; on failure
 * returns OCCUR_ERR_NULL (set or out NULL), OCCUR_ERR_LIBRARY or
 * OCCUR_ERR_PANIC and sets *out to NULL (when out is not NULL). */
int occur_iter_new(const OccurSet *set, OccurIter **out);
/* OCCUR_SOME and fills *out; OCCUR_NONE at the end; OCCUR_ERR_NULL (it or
 * out NULL; the iterator is NOT advanced); OCCUR_ERR_PANIC. After an error
 * the iterator is poisoned: every later call returns the same error. */
int occur_iter_next(OccurIter *it, OccurInstance *out);
/* Why the iterator ended: an OCCUR_END_* code once occur_iter_next or
 * occur_iter_next_string reported the end, OCCUR_END_NOT_YET before that,
 * OCCUR_ERR_NULL when it is NULL, or the error that poisoned it. */
int occur_iter_end_reason(const OccurIter *it);
void occur_iter_free(OccurIter *it);

/* Writes the next instance's RFC 3339 form (with [zone]) into buf and
 * advances; returns the length excluding the NUL (truncates if buf_len is
 * too small). With buf NULL or buf_len 0 it returns the length without
 * advancing. Returns 0 at the end. On error returns an OCCUR_ERR_* code
 * converted to size_t: (size_t)OCCUR_ERR_NULL when it is NULL,
 * (size_t)OCCUR_ERR_PANIC when a panic was caught. Use OCCUR_STRING_ERR. */
size_t occur_iter_next_string(OccurIter *it, char *buf, size_t buf_len);
/* The OCCUR_ERR_* code an occur_iter_next_string return value carries, or
 * 0 when it is a length (or the end). */
#define OCCUR_STRING_ERR(n) ((n) > (size_t)PTRDIFF_MAX ? (int)(ptrdiff_t)(n) : 0)

/* Instances with key in [lo, hi). Writes up to cap into out and returns the
 * total count (>= 0), or OCCUR_ERR_NULL (set NULL, or out NULL with
 * cap > 0), OCCUR_ERR_LIBRARY, OCCUR_ERR_PANIC. */
int64_t occur_set_between(const OccurSet *set, int64_t lo, int64_t hi, OccurInstance *out, size_t cap);
/* OCCUR_SOME if an instance has exactly this key, OCCUR_NONE if not, or a
 * negative OCCUR_ERR_* code. */
int occur_set_contains(const OccurSet *set, int64_t key);
/* OCCUR_SOME and fills *out if the set has an n-th instance (0-based);
 * OCCUR_NONE if it has fewer; OCCUR_ERR_NULL, OCCUR_ERR_LIBRARY or
 * OCCUR_ERR_PANIC on error (*out untouched). */
int occur_set_nth(const OccurSet *set, uint64_t n, OccurInstance *out);
/* Like occur_set_nth; on OCCUR_NONE also writes the OCCUR_END_* reason the
 * set has no n-th instance into *end (OCCUR_END_RANGE when it would lie
 * past the supported range). OCCUR_ERR_NULL if set, out or end is NULL. */
int occur_set_nth_or_end(const OccurSet *set, uint64_t n, OccurInstance *out, int *end);

#ifdef __cplusplus
}
#endif
#endif
