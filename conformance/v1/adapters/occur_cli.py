#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Reference adapter: the occur command-line tool behind the conformance/v1
adapter protocol (README.md, "Adapter protocol").

Reads one request per line on stdin, runs
`occur --limit LIMIT --compat PRESET` with the case input on its stdin, and
writes one response per line. Exit status 0 is an answer, 2 a rejected
input, 3 the step budget (a "limit" error); anything else is an internal
error. Output lines are converted to the suite's instance form.

Usage: occur_cli.py --bin PATH_TO_OCCUR [--jobs N] [--timeout SECONDS]
"""
import argparse
import json
import re
import subprocess
import sys
import threading
from concurrent.futures import ThreadPoolExecutor

PRESETS = {"strict", "libical", "dateutil", "rust-rrule", "rrule-js", "shipmonk", "rfc8984"}
RX_DATE = re.compile(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})$")
RX_DT = re.compile(
    r"^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})"
    r"(Z|[+-][0-9]{2}:[0-9]{2}(?::[0-9]{2})?)?(?:\[(.+)\])?$"
)


def instance(line):
    """occur's RFC 3339 / RFC 9557 line -> the suite's instance form."""
    m = RX_DATE.match(line)
    if m:
        return "".join(m.groups())
    m = RX_DT.match(line)
    if not m:
        raise ValueError(f"unexpected output line {line!r}")
    y, mo, d, h, mi, s, off, zone = m.groups()
    wall = f"{y}{mo}{d}T{h}{mi}{s}"
    if off == "Z" and zone is None:
        return wall + "Z"
    if off and zone:
        return wall + off.replace(":", "")
    return wall


def answer(binary, timeout, req):
    rid, preset = req["id"], req.get("preset", "strict")
    if preset not in PRESETS:
        return {"id": rid, "status": "unsupported", "message": f"no preset {preset}"}
    args = [binary, "--limit", str(int(req.get("limit", 1000))), "--compat", preset]
    try:
        p = subprocess.run(args, input=req["input"].encode(), capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return {"id": rid, "status": "error", "error": "timeout", "message": f"over {timeout} s"}
    msg = p.stderr.decode(errors="replace").strip()
    if p.returncode == 0:
        out = p.stdout.decode().split("\n")[:-1] if p.stdout else []
        try:
            return {"id": rid, "status": "ok", "instances": [instance(x) for x in out]}
        except ValueError as e:
            return {"id": rid, "status": "error", "error": "internal", "message": str(e)}
    kind = {2: "reject", 3: "limit"}.get(p.returncode, "internal")
    return {"id": rid, "status": "error", "error": kind, "message": msg[:500]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--timeout", type=float, default=60)
    a = ap.parse_args()
    lock = threading.Lock()

    def one(line):
        req = json.loads(line)
        try:
            r = answer(a.bin, a.timeout, req)
        except Exception as e:  # report, never drop a case
            r = {"id": req.get("id"), "status": "error", "error": "internal", "message": repr(e)}
        with lock:
            sys.stdout.write(json.dumps(r) + "\n")
            sys.stdout.flush()

    with ThreadPoolExecutor(max_workers=a.jobs) as ex:
        for line in sys.stdin:
            if line.strip():
                ex.submit(one, line)


if __name__ == "__main__":
    main()
