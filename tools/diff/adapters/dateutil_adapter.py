#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""python-dateutil behind the tools/diff adapter protocol (the conformance/v1
protocol without presets): one JSON request per line on stdin, one response
per line on stdout. Uses rrulestr(..., forceset=True), which reads DTSTART,
RRULE, RDATE and EXDATE with their TZID parameters."""
import itertools
import json
import sys

from dateutil import rrule, tz


def form(d):
    wall = d.strftime("%Y%m%dT%H%M%S")
    if d.tzinfo is None:
        return wall
    off = d.utcoffset()
    if d.tzinfo == tz.UTC or d.tzinfo == tz.tzutc():
        return wall + "Z"
    s = int(off.total_seconds())
    sign = "-" if s < 0 else "+"
    s = abs(s)
    return wall + "%s%02d%02d" % (sign, s // 3600, (s % 3600) // 60) + ("%02d" % (s % 60) if s % 60 else "")


for line in sys.stdin:
    if not line.strip():
        continue
    req = json.loads(line)
    try:
        st = rrule.rrulestr(req["input"], forceset=True)
        out = [form(d) for d in itertools.islice(st, int(req["limit"]))]
        resp = {"id": req["id"], "status": "ok", "instances": out}
    except Exception as e:  # dateutil raises ValueError and others for bad input
        resp = {"id": req["id"], "status": "error", "error": "reject", "message": repr(e)[:300]}
    print(json.dumps(resp), flush=True)
