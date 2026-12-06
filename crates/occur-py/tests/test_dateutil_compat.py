# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""The drop-in ``occur.dateutil`` against python-dateutil itself (end state,
build step 6). Skipped when python-dateutil is not installed.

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
import random
import signal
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


def _alarm(_signum, _frame):
    raise _Timeout()


def _run(rrulestr, text, n):
    """("ok", first n instances) or ("reject", reason). python-dateutil can
    search for a long time for a rule with no further instance (until year
    9999), so a run is stopped after TIMEOUT seconds and its answer is the
    instances it gave until then: the outcome is then the same whether the
    search ends just before or just after the timeout, on any machine. The
    timeout needs signal.SIGALRM, so it is not applied on Windows."""
    old = signal.signal(signal.SIGALRM, _alarm) if hasattr(signal, "SIGALRM") else None
    if old is not None:
        signal.alarm(TIMEOUT)
    got = []
    try:
        for v in itertools.islice(rrulestr(text, forceset=True), n):
            got.append(_norm(v))
        return "ok", got
    except _Timeout:
        return "ok", got
    except Exception as e:  # noqa: BLE001 - every failure is an outcome here
        return "reject", f"{type(e).__name__}: {str(e).splitlines()[0] if str(e) else ''}"
    finally:
        if old is not None:
            signal.alarm(0)
            signal.signal(signal.SIGALRM, old)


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
    if "DATE-TIME" in detail:
        return "datetime-syntax"
    if any(w in detail for w in ("out of range", "bad BY", "positive integer", "more than once")):
        return "invalid-value"
    return "unclassified"


def compare_corpus():
    """(number of cases, {id: (outcome, detail)}) for every case where
    python-dateutil and occur.dateutil differ."""
    cases = _cases()
    diff = {}
    for c in cases:
        exp = c["expect"]
        n = min(MAX_INSTANCES, max(1, len(exp.get("instances", [])) or MAX_INSTANCES))
        a = _run(du.rrulestr, c["input"], n)
        b = _run(od.rrulestr, c["input"], n)
        if a[0] == "reject" and b[0] == "reject":
            continue
        if a == b:
            continue
        if a[0] == "reject":
            diff[c["id"]] = ("dateutil-rejects", a[1])
        elif b[0] == "reject":
            diff[c["id"]] = ("occur-rejects", b[1])
        else:
            diff[c["id"]] = ("differ", "")
    return len(cases), diff


def test_conformance_cases_against_dateutil():
    n, diff = compare_corpus()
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


def write_known():
    """Rewrite dateutil_differences.json from a run (python3
    test_dateutil_compat.py --write, with occur and python-dateutil
    importable)."""
    n, diff = compare_corpus()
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
