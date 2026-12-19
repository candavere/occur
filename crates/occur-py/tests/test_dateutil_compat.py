# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""The drop-in ``occur.dateutil`` against python-dateutil itself.
Skipped when python-dateutil is not installed.

Part 1 checks the API on hand-written cases. Part 2 runs every
conformance/v1 case (the JSCalendar reference set as a seeded sample)
through ``dateutil.rrule.rrulestr(text, forceset=True)`` and
``occur.dateutil.rrulestr(text, forceset=True)`` and compares the first
instances. Every case where the two differ is listed, with its class, in
dateutil_differences.json; the test fails on a difference that is not
listed and on a listed one that no longer happens. The classes are
explained in docs/incompatibilities.md, section "python-dateutil drop-in
(occur.dateutil)".
"""
import datetime as dt
import itertools
import json
import multiprocessing as mp
import random
import time
from pathlib import Path
from zoneinfo import ZoneInfo

import pytest

du = pytest.importorskip("dateutil.rrule")
import occur  # noqa: E402
from occur import dateutil as od  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
CASES = ROOT / "conformance" / "v1" / "cases"
KNOWN = Path(__file__).with_name("dateutil_differences.json")
SEED = 20261203
JSCAL_SAMPLE = 100
MAX_INSTANCES = 50
TIMEOUT = 5
WORKER_START_TIMEOUT = 30

NY = ZoneInfo("America/New_York")


# ---- part 1: the API ----------------------------------------------------


def test_rrule_matches_dateutil_on_basic_rules():
    start = dt.datetime(1997, 9, 2, 9)
    for kw in [
        dict(freq=du.YEARLY, count=3),
        dict(freq=du.MONTHLY, count=5, byweekday=(du.MO(1), du.FR(-1))),
        dict(freq=du.WEEKLY, interval=2, count=6, byweekday=(du.TU, du.TH), wkst=du.SU),
        dict(freq=du.DAILY, until=dt.datetime(1997, 9, 10, 9)),
        dict(freq=du.MONTHLY, count=4, bymonthday=(-1, 15), bysetpos=-1),
        dict(freq=du.HOURLY, count=4, byminute=(0, 30)),
        dict(freq=du.YEARLY, count=3, byyearday=(1, 100)),
        dict(freq=du.YEARLY, count=3, byweekno=20, byweekday=du.MO),
    ]:
        ours = dict(kw)
        if "byweekday" in ours:
            wd = ours["byweekday"]
            conv = lambda w: od.weekday(w.weekday, w.n)  # noqa: E731
            ours["byweekday"] = tuple(conv(w) for w in wd) if isinstance(wd, tuple) else conv(wd)
        if "wkst" in ours:
            ours["wkst"] = od.weekday(ours["wkst"].weekday)
        want = list(du.rrule(dtstart=start, **kw))
        got = list(od.rrule(dtstart=start, **ours))
        assert got == want, kw


def test_rrule_queries_match_dateutil():
    start = dt.datetime(2026, 1, 5, 9, tzinfo=NY)
    a = du.rrule(du.DAILY, dtstart=start, count=20)
    b = od.rrule(od.DAILY, dtstart=start, count=20)
    t = dt.datetime(2026, 1, 10, 9, tzinfo=NY)
    assert list(b) == list(a)
    assert b.after(t) == a.after(t) and b.after(t, inc=True) == a.after(t, inc=True)
    assert b.before(t) == a.before(t) and b.before(t, inc=True) == a.before(t, inc=True)
    u = dt.datetime(2026, 1, 15, 9, tzinfo=NY)
    assert b.between(t, u) == a.between(t, u)
    assert b.between(t, u, inc=True) == a.between(t, u, inc=True)
    assert b[3] == a[3] and b[-1] == a[-1] and b[2:9:3] == a[2:9:3]
    assert b.count() == a.count() == 20
    assert (t in b) and (t in a)
    assert list(b.xafter(t, count=3)) == list(a.xafter(t, count=3))
    assert list(b.replace(count=2)) == list(a.replace(count=2))
    assert all(isinstance(x.tzinfo, ZoneInfo) for x in b)


def test_rrule_takes_dateutil_tz_objects():
    from dateutil import tz

    start = dt.datetime(2026, 3, 7, 9, tzinfo=tz.gettz("America/New_York"))
    a = list(du.rrule(du.DAILY, dtstart=start, count=4))
    b = list(od.rrule(od.DAILY, dtstart=start, count=4))
    assert b == a  # the same instants
    start = dt.datetime(2026, 3, 7, 9, tzinfo=tz.tzutc())
    assert list(od.rrule(od.DAILY, dtstart=start, count=2)) == list(du.rrule(du.DAILY, dtstart=start, count=2))


def test_dates_become_midnight_as_in_dateutil():
    a = list(du.rrule(du.DAILY, dtstart=dt.date(2026, 1, 5), count=2))
    b = list(od.rrule(od.DAILY, dtstart=dt.date(2026, 1, 5), count=2))
    assert b == a == [dt.datetime(2026, 1, 5), dt.datetime(2026, 1, 6)]


def test_rruleset_matches_dateutil():
    start = dt.datetime(2026, 1, 5, 9)

    def build(m):
        s = m.rruleset()
        s.rrule(m.rrule(m.DAILY, dtstart=start, count=10))
        s.rdate(dt.datetime(2026, 1, 30, 9))
        s.exdate(dt.datetime(2026, 1, 7, 9))
        s.exrule(m.rrule(m.WEEKLY, dtstart=start, count=2))
        return s

    a, b = build(du), build(od)
    assert list(b) == list(a)
    t = dt.datetime(2026, 1, 8, 12)
    assert b.after(t) == a.after(t) and b.before(t) == a.before(t)
    only_rdates = od.rruleset()
    only_rdates.rdate(dt.datetime(2026, 1, 3))
    only_rdates.rdate(dt.datetime(2026, 1, 1))
    assert list(only_rdates) == [dt.datetime(2026, 1, 1), dt.datetime(2026, 1, 3)]
    assert list(od.rruleset()) == []


def test_rrulestr_matches_dateutil():
    for text in [
        "DTSTART:19970902T090000\nRRULE:FREQ=YEARLY;COUNT=3",
        "DTSTART;TZID=America/New_York:20260307T093000\nRRULE:FREQ=DAILY;COUNT=3",
        "DTSTART:19970902T090000\nRRULE:FREQ=DAILY;COUNT=5\nEXDATE:19970903T090000\nRDATE:19970910T090000",
    ]:
        a, b = du.rrulestr(text), od.rrulestr(text)
        assert type(b).__name__ == type(a).__name__
        assert list(itertools.islice(b, 10)) == list(itertools.islice(a, 10)), text
    start = dt.datetime(2026, 1, 5, 9)
    a = du.rrulestr("FREQ=WEEKLY;COUNT=3", dtstart=start)
    b = od.rrulestr("FREQ=WEEKLY;COUNT=3", dtstart=start)
    assert list(b) == list(a)
    assert isinstance(od.rrulestr("FREQ=WEEKLY;COUNT=3", dtstart=start, forceset=True), od.rruleset)


def test_documented_differences():
    # docs/incompatibilities.md: dtstart is required.
    with pytest.raises(TypeError):
        od.rrule(od.DAILY, count=2)
    with pytest.raises(TypeError):
        od.rrulestr("FREQ=DAILY;COUNT=2")
    with pytest.raises(occur.UnsupportedError):
        od.rrule(od.YEARLY, dtstart=dt.datetime(2026, 1, 1), byeaster=0)
    with pytest.raises(occur.UnsupportedError):
        od.rrulestr("DTSTART:20260101T000000\nRRULE:FREQ=DAILY", ignoretz=True)
    # RFC 5545 forbids BYWEEKNO with MONTHLY; python-dateutil accepts it.
    with pytest.raises(occur.RuleError):
        list(od.rrule(od.MONTHLY, dtstart=dt.datetime(2026, 1, 1), byweekno=1, count=1))
    # DST gaps: python-dateutil returns the nonexistent 02:30 (the same
    # instant as Occur's 03:30 EDT, but PEP 495 makes an inter-zone == of a
    # gap time False); Occur returns a wall time that exists.
    gap = "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=2"
    a, b = list(du.rrulestr(gap)), list(od.rrulestr(gap))
    assert (a[1].hour, b[1].hour) == (2, 3)
    assert a[1].timestamp() == b[1].timestamp()
    # A fixed offset that is not UTC has no IANA name.
    with pytest.raises(occur.UsageError):
        od.rrule(od.DAILY, dtstart=dt.datetime(2026, 1, 1, tzinfo=dt.timezone(dt.timedelta(hours=1))))
    s = od.rruleset()
    s.rrule(od.rrule(od.DAILY, dtstart=dt.datetime(2026, 1, 1), count=2))
    s.rrule(od.rrule(od.DAILY, dtstart=dt.datetime(2026, 1, 2), count=2))
    with pytest.raises(occur.UsageError):
        list(s)


def test_weekday_objects():
    assert repr(od.MO) == "MO" and repr(od.FR(-1)) == "FR(-1)" and repr(od.TU(+2)) == "TU(+2)"
    assert od.MO(1) == od.MO(+1) and od.MO != od.MO(1)
    with pytest.raises(ValueError):
        od.MO(0)
    assert od.FREQNAMES[od.SECONDLY] == "SECONDLY"
    assert occur.rrule is od.rrule and occur.rrulestr is od.rrulestr and occur.rruleset is od.rruleset


# ---- part 2: the conformance cases --------------------------------------


def _cases():
    out = []
    jscal = []
    for f in sorted(CASES.glob("*.jsonl")):
        for line in f.read_text(encoding="utf-8").splitlines():
            c = json.loads(line)
            (jscal if c["source"] == "jscalendar-reference" else out).append(c)
    out += random.Random(SEED).sample(jscal, min(JSCAL_SAMPLE, len(jscal)))
    return out


def _norm(v):
    if isinstance(v, dt.datetime):
        if v.tzinfo is not None and v.utcoffset() is not None:
            return v.astimezone(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        return v.strftime("%Y%m%dT%H%M%S")
    return v.strftime("%Y%m%dT000000")


class _Timeout(Exception):
    pass


# Spawn is portable to Windows; worker startup has its own bounded wait.
_CTX = mp.get_context("spawn")
_WORKERS = {}


def _dateutil_worker(conn, kind):
    """One long-lived process per implementation. It streams normalized
    instances back over a pipe, so a terminated run still has a partial
    answer, and it survives ordinary rejects for reuse on the next case."""
    rrulestr = du.rrulestr if kind == "dateutil" else od.rrulestr
    try:
        conn.send(("ready", None))
        while True:
            try:
                msg = conn.recv()
            except EOFError:
                return
            if msg is None:
                return
            text, n = msg
            try:
                for v in itertools.islice(rrulestr(text, forceset=True), n):
                    conn.send(("instance", _norm(v)))
                conn.send(("done", None))
            except OSError:
                return  # the parent hit the cap and closed its end
            except Exception as e:  # noqa: BLE001 - every failure is an outcome here
                try:
                    conn.send(
                        ("reject", f"{type(e).__name__}: {str(e).splitlines()[0] if str(e) else ''}")
                    )
                except OSError:
                    return
    finally:
        conn.close()


def _kill_worker(kind):
    worker, conn = _WORKERS.pop(kind, (None, None))
    if conn is not None:
        conn.close()
    if worker is not None:
        if worker.is_alive():
            worker.terminate()
        worker.join()


def _run(kind, text, n):
    """Return a completed prefix, a rejection, or a timed-out partial prefix."""
    if kind not in _WORKERS:
        parent, child = _CTX.Pipe(duplex=True)
        worker = _CTX.Process(target=_dateutil_worker, args=(child, kind), daemon=True)
        worker.start()
        child.close()
        _WORKERS[kind] = (worker, parent)
        try:
            if not parent.poll(WORKER_START_TIMEOUT) or parent.recv() != ("ready", None):
                raise RuntimeError(f"{kind} worker did not become ready")
        except (EOFError, OSError, RuntimeError):
            _kill_worker(kind)
            raise
    worker, conn = _WORKERS[kind]
    got = []
    try:
        conn.send((text, n))
        deadline = time.monotonic() + TIMEOUT
        while True:
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not conn.poll(remaining):
                raise _Timeout()
            tag, payload = conn.recv()
            if tag == "instance":
                got.append(payload)
            elif tag == "done":
                return "ok", got
            elif tag == "reject":
                return "reject", (payload, got)
            else:
                raise RuntimeError(f"unexpected worker message: {tag}")
    except _Timeout:
        _kill_worker(kind)
        return "timeout", got
    except (EOFError, OSError) as e:
        _kill_worker(kind)
        raise RuntimeError(f"dateutil worker died: {e}") from e


# The classes, each explained in docs/incompatibilities.md, section
# "python-dateutil drop-in (occur.dateutil)".
CLASSES = {
    "rfc5545-must-not": "a rule part RFC 5545 forbids with this FREQ (or BYSETPOS alone, UNTIL with COUNT); python-dateutil expands it, Occur rejects it (ADR-0029)",
    "invalid-value": "a rule part value outside the RFC 5545 grammar (out of range, zero, repeated FREQ); python-dateutil accepts it, Occur rejects it (ADR-0029)",
    "datetime-syntax": "a DATE-TIME that is not RFC 5545 syntax; python-dateutil's free-form parser reads it, Occur rejects it",
    "until-not-utc": "a floating UNTIL with a zoned DTSTART: python-dateutil rejects it, the dateutil preset reads it in DTSTART's zone (UntilPolicy::Lenient)",
    "rscale": "RFC 7529 RSCALE: python-dateutil has no calendar scales",
    "never-matches": "a rule with no instance after DTSTART: python-dateutil rejects it, Occur ends the set (ADR-0010)",
    "mixed-byday-ordinals": "MONTHLY BYDAY mixing plain weekdays and ordinals: python-dateutil returns no instance, Occur expands both kinds (RFC 5545 section 3.3.10)",
    "setpos-first-period": "BYSETPOS in a first period that starts before DTSTART: python-dateutil counts from DTSTART on (SetPosPolicy, not implemented)",
    "byweekno-year": "BYWEEKNO near a year boundary: the YEARLY period is the calendar year (ADR-0023, decided)",
}

DIFFER = {
    "ical.net-014": "byweekno-year",
    "ical.net-015": "byweekno-year",
    "libical-bug-5": "byweekno-year",
    "ical.net-039": "setpos-first-period",
    "ical.net-052": "mixed-byday-ordinals",
    "occur-a-005": "mixed-byday-ordinals",
    "sabre-036": "mixed-byday-ordinals",
}


def classify(cid, outcome, detail):
    """The class of one difference, from the outcome and the reject text;
    cases where both expand but disagree are classified by hand (DIFFER)."""
    if outcome == "differ":
        return DIFFER.get(cid, "unclassified")
    if outcome == "dateutil-rejects":
        if "UNTIL values must be specified in UTC" in detail:
            return "until-not-utc"
        if "RSCALE" in detail:
            return "rscale"
        if "empty" in detail:
            return "never-matches"
        return "unclassified"
    if "MUST" in detail or "requires FREQ" in detail:
        return "rfc5545-must-not"
    if "DATE-TIME" in detail or "requires VALUE=DATE" in detail:
        return "datetime-syntax"
    if any(w in detail for w in ("out of range", "bad BY", "positive integer", "more than once")):
        return "invalid-value"
    return "unclassified"


def _compare(a, b):
    """Compare completed answers or a difference already proved by a partial prefix."""
    if a[0] == b[0] == "reject":
        return None
    if a[0] == "reject" or b[0] == "reject":
        which, rejected, other = ("dateutil-rejects", a, b) if a[0] == "reject" else ("occur-rejects", b, a)
        reason, prefix = rejected[1]
        # The other side may eventually reject too. Only count a difference
        # if it completed or already emitted a value the rejected run did not.
        if other[0] == "ok" or other[1] != prefix[:len(other[1])]:
            return which, reason
    if a[0] == b[0] == "ok":
        return None if a[1] == b[1] else ("differ", "")
    if "reject" not in (a[0], b[0]):
        if any(x != y for x, y in zip(a[1], b[1])):
            return "differ", ""
        if (a[0] == "ok" and len(a[1]) < len(b[1])) or (b[0] == "ok" and len(b[1]) < len(a[1])):
            return "differ", ""
    return "inconclusive", {"dateutil": a, "occur": b}


def compare_corpus():
    """Return case count, demonstrated differences and separately recorded resource limits."""
    cases = _cases()
    diff, bounded = {}, {}
    for c in cases:
        exp = c["expect"]
        n = min(MAX_INSTANCES, max(1, len(exp.get("instances", [])) or MAX_INSTANCES))
        a = _run("dateutil", c["input"], n)
        b = _run("occur", c["input"], n)
        result = _compare(a, b)
        if result is None:
            continue
        if result[0] == "inconclusive":
            evidence = {"requested": n, **result[1]}
            if exp.get("or_error") != "limit":
                raise AssertionError(f"{c['id']}: comparison timed out: {evidence}")
            bounded[c["id"]] = evidence
        else:
            diff[c["id"]] = result
    return len(cases), diff, bounded


def test_conformance_cases_against_dateutil(record_property):
    n, diff, bounded = compare_corpus()
    record_property("resource_limited_comparisons", json.dumps(bounded, sort_keys=True))
    if bounded:
        print("Resource-limited comparisons (not verified equal):", bounded)
    known = json.loads(KNOWN.read_text(encoding="utf-8"))
    assert n == known["cases"]
    listed = known["differences"]
    new = {k: v for k, v in diff.items() if listed.get(k, {}).get("outcome") != v[0]}
    gone = sorted(k for k in listed if k not in diff)
    assert not new, f"differences not in {KNOWN.name}: {new}"
    assert not gone, f"listed differences that no longer happen: {gone}"
    for cid, (outcome, detail) in diff.items():
        assert listed[cid]["class"] == classify(cid, outcome, detail) != "unclassified", cid
    assert set(known["classes"]) == set(CLASSES)


@pytest.mark.parametrize("kind", ["dateutil", "occur"])
def test_day_end_probe_completes_in_dateutil_mode(kind):
    c = next(c for c in _cases() if c["id"] == "occur-c-003")
    assert _run(kind, c["input"], 2) == ("ok", ["20260101T235959", "20270101T235959"])


@pytest.mark.parametrize("case", ["slow startup", "no readiness", "slow rule"])
def test_worker_budgets_are_separate(monkeypatch, case):
    from unittest.mock import Mock

    conn, child, worker = Mock(), Mock(), Mock()
    now = [0.0]

    def poll(seconds):
        if not conn.send.called:
            delay = TIMEOUT + 1
            now[0] += delay
            return case != "no readiness" and seconds >= delay
        return seconds > 0 and not (case == "slow rule" and conn.recv.call_count == 2)

    conn.poll.side_effect = poll
    conn.recv.side_effect = [("ready", None), ("instance", "first"), ("done", None)]
    monkeypatch.setattr(_CTX, "Pipe", lambda **kw: (conn, child))
    monkeypatch.setattr(_CTX, "Process", lambda **kw: worker)
    monkeypatch.setattr(time, "monotonic", lambda: now[0])
    try:
        if case == "no readiness":
            with pytest.raises(RuntimeError, match="did not become ready"):
                _run("probe", "rule", 1)
            conn.send.assert_not_called()
        elif case == "slow rule":
            assert _run("probe", "rule", 2) == ("timeout", ["first"])
        else:
            assert _run("probe", "rule", 1) == ("ok", ["first"])
    finally:
        _kill_worker("probe")


def test_partial_comparisons_do_not_claim_equality():
    empty = ("ok", [])
    incomplete = ("timeout", [])
    for a, b in [(empty, incomplete), (incomplete, empty), (incomplete, incomplete)]:
        assert _compare(a, b) == ("inconclusive", {"dateutil": a, "occur": b})
    assert _compare(empty, empty) is None
    assert _compare(("ok", ["a"]), ("ok", ["b"])) == ("differ", "")
    assert _compare(("timeout", ["a"]), ("ok", ["b"])) == ("differ", "")
    assert _compare(("timeout", ["a"]), ("reject", ("bad", []))) == ("occur-rejects", "bad")
    partial, later_reject = ("timeout", ["a"]), ("reject", ("bad", ["a"]))
    assert _compare(partial, later_reject) == ("inconclusive", {"dateutil": partial, "occur": later_reject})


def write_known():
    """Rewrite dateutil_differences.json from a run (python3
    test_dateutil_compat.py --write, with occur and python-dateutil
    importable)."""
    n, diff, bounded = compare_corpus()
    if bounded:
        print("Resource-limited comparisons (not verified equal):", bounded)
    out = {
        "about": "Cases of conformance/v1 where python-dateutil and occur.dateutil differ; see test_dateutil_compat.py",
        "dateutil": __import__("dateutil").__version__,
        "cases": n,
        "classes": CLASSES,
        "differences": {
            cid: {"outcome": o, "class": classify(cid, o, d), "detail": d} for cid, (o, d) in sorted(diff.items())
        },
    }
    KNOWN.write_text(json.dumps(out, indent=1, sort_keys=True, ensure_ascii=True) + "\n", encoding="utf-8")
    return out


if __name__ == "__main__":
    import collections
    import sys

    if "--write" in sys.argv:
        o = write_known()
        print(o["cases"], len(o["differences"]))
        print(collections.Counter(v["class"] for v in o["differences"].values()))
        print(collections.Counter(v["outcome"] for v in o["differences"].values()))
