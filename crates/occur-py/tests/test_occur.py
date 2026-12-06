# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""pytest suite of the Python package (ADR-0041; end state, build step 6);
run by scripts/py_test.sh. Expected values are hand-derived, as in the
Rust suites."""
import datetime as dt
import threading
from zoneinfo import ZoneInfo

import pytest

import occur

NY = ZoneInfo("America/New_York")
UTC = dt.timezone.utc
NY_DAILY = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5"


def test_layer1_parse_with_a_string_start():
    got = list(occur.parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"))
    berlin = ZoneInfo("Europe/Berlin")
    assert got == [
        dt.datetime(2026, 1, 5, 9, tzinfo=berlin),
        dt.datetime(2026, 1, 7, 9, tzinfo=berlin),
        dt.datetime(2026, 1, 12, 9, tzinfo=berlin),
        dt.datetime(2026, 1, 14, 9, tzinfo=berlin),
    ]
    assert all(t.tzinfo is berlin for t in got)


def test_layer1_start_forms():
    floating = list(occur.parse("FREQ=DAILY;COUNT=2", dt.datetime(2026, 1, 5, 9)))
    assert floating == [dt.datetime(2026, 1, 5, 9), dt.datetime(2026, 1, 6, 9)]
    assert floating[0].tzinfo is None
    utc = list(occur.parse("FREQ=HOURLY;COUNT=2", dt.datetime(2026, 1, 5, 9, tzinfo=UTC)))
    assert utc == [dt.datetime(2026, 1, 5, 9, tzinfo=UTC), dt.datetime(2026, 1, 5, 10, tzinfo=UTC)]
    assert utc[0].tzinfo is UTC
    zoned = list(occur.parse("FREQ=DAILY;COUNT=1", dt.datetime(2026, 1, 5, 9, tzinfo=NY)))
    assert zoned[0].tzinfo is NY
    dates = list(occur.parse("FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3", dt.date(2026, 1, 31)))
    assert dates == [dt.date(2026, 1, 31), dt.date(2026, 2, 28), dt.date(2026, 3, 31)]
    assert type(dates[0]) is dt.date
    assert list(occur.parse("RRULE:FREQ=YEARLY;COUNT=1", "DTSTART:20260105T090000")) == [
        dt.datetime(2026, 1, 5, 9)
    ]


def test_dtstart_is_required():
    with pytest.raises(TypeError):
        occur.parse("FREQ=DAILY")  # type: ignore[call-arg]
    with pytest.raises(TypeError):
        occur.parse("FREQ=DAILY", None)  # type: ignore[arg-type]
    with pytest.raises(occur.UsageError):
        occur.parse("FREQ=DAILY", dt.datetime(2026, 1, 5, tzinfo=dt.timezone(dt.timedelta(hours=2))))


def test_gap_shift_and_skip():
    # ADR-0005: 2025-03-09 02:30 does not exist in New York; shifted to
    # 03:30 EDT by default, dropped (and not counted) with gap="skip".
    s = occur.RecurrenceSet(NY_DAILY)
    got = list(s)
    assert got[2] == dt.datetime(2025, 3, 9, 3, 30, tzinfo=NY)
    assert got[2].utcoffset() == dt.timedelta(hours=-4)
    assert got[0].utcoffset() == dt.timedelta(hours=-5)
    skip = occur.RecurrenceSet(NY_DAILY, gap="skip")
    assert [t.day for t in skip] == [7, 8, 10, 11, 12]
    with pytest.raises(occur.UsageError, match="gap policy"):
        occur.RecurrenceSet(NY_DAILY, gap="fold")


def test_fold_second_pass_has_fold_1():
    # 2026-11-01 01:30 happens twice in New York: 05:30Z (EDT) and 06:30Z
    # (EST, Python's fold=1). The conversion picks the fold whose offset is
    # Occur's.
    first = occur._value((1793511000, "zoned", 2026, 11, 1, 1, 30, 0, -4 * 3600, "America/New_York"))
    second = occur._value((1793514600, "zoned", 2026, 11, 1, 1, 30, 0, -5 * 3600, "America/New_York"))
    assert (first.fold, second.fold) == (0, 1)
    assert second.timestamp() - first.timestamp() == 3600
    assert first.timestamp() == 1793511000
    # An RDATE given in UTC stays a UTC value in a zoned set.
    s = occur.RecurrenceSet("DTSTART;TZID=America/New_York:20261101T003000\nRDATE:20261101T063000Z")
    got = list(s)
    assert got[1] == dt.datetime(2026, 11, 1, 6, 30, tzinfo=UTC)
    # PEP 495: an inter-zone == with a fold=1 time is always False, so
    # compare instants.
    assert got[1].timestamp() == second.timestamp()
    assert got[1].tzinfo is UTC


def test_zone_without_iana_name_gets_a_fixed_offset():
    v = occur._value((0, "zoned", 1970, 1, 1, 1, 0, 0, 3600, None))
    assert v.utcoffset() == dt.timedelta(hours=1) and v.timestamp() == 0


def test_errors_are_one_line_with_details():
    with pytest.raises(occur.RuleError) as e:
        occur.parse("FREQ=DAILY;;COUNT=3", "20260105T090000")
    err = e.value
    assert str(err) == "invalid RRULE: empty part (two semicolons in a row?)"
    assert isinstance(err, occur.OccurError) and isinstance(err, ValueError)
    assert err.kind == "rule"
    d = err.details()
    assert d["property"] == "RRULE"
    assert d["position"] == 2
    assert d["rfc"] == "RFC 5545 \u00a73.3.10"
    assert d["message"]
    with pytest.raises(occur.InvalidValueError):
        occur.parse("FREQ=DAILY", "2026-01-05")
    with pytest.raises(occur.UsageError, match="unknown compat preset"):
        occur.parse("FREQ=DAILY", "20260105T090000", compat="nope")


def test_iteration_rev_nth():
    s = occur.RecurrenceSet("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3")
    fwd = list(s)
    assert list(s.iter_rev()) == fwd[::-1]
    assert s.nth(1) == fwd[1]
    assert s.nth(3) is None
    assert s.nth_or_end(3) == (None, "count")
    assert s.nth_or_end(0) == (fwd[0], None)
    assert s.end_reason() == "count"
    with pytest.raises(occur.UnboundedError):
        list(occur.parse("FREQ=DAILY", "20260105T090000").iter_rev())


def test_long_iteration_crosses_batches():
    s = occur.parse("FREQ=MINUTELY;COUNT=1000", "20260105T000000Z")
    got = list(s)
    assert len(got) == 1000
    assert got[-1] == dt.datetime(2026, 1, 5, 16, 39, tzinfo=UTC)
    assert list(s.iter_rev())[0] == got[-1]


def test_after_before_between_follow_dateutil():
    s = occur.parse("FREQ=DAILY", "20260105T090000")
    t = dt.datetime(2026, 1, 7, 9)
    assert s.after(t) == dt.datetime(2026, 1, 8, 9)
    assert s.after(t, inc=True) == t
    assert s.before(t) == dt.datetime(2026, 1, 6, 9)
    assert s.before(t, inc=True) == t
    assert s.before(dt.datetime(2026, 1, 5, 9)) is None
    lo, hi = dt.datetime(2026, 1, 6, 9), dt.datetime(2026, 1, 9, 9)
    assert s.between(lo, hi) == [dt.datetime(2026, 1, 7, 9), dt.datetime(2026, 1, 8, 9)]
    assert len(s.between(lo, hi, inc=True)) == 4
    # A fraction of a second: inclusive or not makes no difference.
    half = dt.datetime(2026, 1, 7, 9, 0, 0, 500000)
    assert s.after(half) == s.after(half, inc=True) == dt.datetime(2026, 1, 8, 9)
    assert s.before(half) == s.before(half, inc=True) == t
    assert s.between(half, dt.datetime(2026, 1, 9, 9, 0, 0, 1), inc=False) == [
        dt.datetime(2026, 1, 8, 9),
        dt.datetime(2026, 1, 9, 9),
    ]
    with pytest.raises(TypeError):
        s.after(dt.datetime(2026, 1, 7, tzinfo=UTC))


def test_zoned_queries_take_any_aware_datetime():
    s = occur.RecurrenceSet(NY_DAILY)
    t = dt.datetime(2025, 3, 9, 7, 30, tzinfo=UTC)  # 03:30 EDT
    assert s.after(t, inc=True) == dt.datetime(2025, 3, 9, 3, 30, tzinfo=NY)
    assert t in s
    assert dt.datetime(2025, 3, 9, 7, 31, tzinfo=UTC) not in s
    assert dt.datetime(2025, 3, 9, 3, 30) not in s  # naive against a zoned set
    with pytest.raises(TypeError):
        s.between(dt.datetime(2025, 3, 1), dt.datetime(2025, 4, 1))


def test_date_sets_take_dates():
    s = occur.parse("FREQ=DAILY", dt.date(2026, 1, 5))
    assert s.after(dt.date(2026, 1, 6)) == dt.date(2026, 1, 7)
    assert s.before(dt.date(2026, 1, 6), inc=True) == dt.date(2026, 1, 6)
    assert dt.date(2026, 1, 9) in s
    assert dt.datetime(2026, 1, 9) in s
    assert dt.datetime(2026, 1, 9, 1) not in s
    assert len(s.between(dt.date(2026, 1, 5), dt.date(2026, 2, 5))) == 30


def test_between_stops_at_the_limit():
    assert occur.DEFAULT_COLLECTION_LIMIT == 100_000
    s = occur.parse("FREQ=DAILY", "20260105T090000", limit=3)
    assert s.limit == 3
    with pytest.raises(occur.LimitExceeded, match="more than 3 instances"):
        s.between(dt.datetime(2026, 1, 1), dt.datetime(2027, 1, 1))
    assert len(s.between(dt.datetime(2026, 1, 5, 9), dt.datetime(2026, 1, 7, 9), inc=True)) == 3
    d = occur.parse("FREQ=SECONDLY", "20260105T000000Z")
    assert d.limit == occur.DEFAULT_COLLECTION_LIMIT
    with pytest.raises(occur.LimitExceeded) as e:
        d.between(dt.datetime(2026, 1, 5, tzinfo=UTC), dt.datetime(2026, 1, 7, tzinfo=UTC))
    assert e.value.kind == "limit-exceeded"


def test_step_budget():
    s = occur.parse("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "20260105T090000", step_budget=5)
    assert s.step_budget == 5
    with pytest.raises(occur.StepBudgetExceeded):
        s.nth(3)
    assert occur.parse("FREQ=DAILY", "20260105T090000").step_budget == occur.DEFAULT_STEP_BUDGET


def test_compat_presets():
    assert "dateutil" in occur.COMPAT_PRESETS and "strict" in occur.COMPAT_PRESETS
    rule = "FREQ=MONTHLY;BYMONTHDAY=15;COUNT=2"
    strict = occur.parse(rule, "20260105T090000")
    du = occur.parse(rule, "20260105T090000", compat="dateutil")
    assert strict.compat == "strict" and du.compat == "dateutil"
    # RFC 5545: DTSTART is the first instance; dateutil drops a DTSTART
    # the rule does not match.
    assert list(strict)[0] == dt.datetime(2026, 1, 5, 9)
    assert list(du) == [dt.datetime(2026, 1, 15, 9), dt.datetime(2026, 2, 15, 9)]


def test_overrides_and_instances():
    s = occur.RecurrenceSet("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3")
    s2 = s.with_override("20260106T090000", dt.datetime(2026, 1, 6, 15)).with_override(
        dt.datetime(2026, 1, 7, 9)
    )
    assert s.overrides == []
    o = s2.overrides
    assert o[0] == occur.Override(dt.datetime(2026, 1, 6, 9), dt.datetime(2026, 1, 6, 15), False)
    assert o[1].start is None
    inst = list(s2.instances())
    assert inst == [
        occur.Instance(dt.datetime(2026, 1, 5, 9), dt.datetime(2026, 1, 5, 9)),
        occur.Instance(dt.datetime(2026, 1, 6, 15), dt.datetime(2026, 1, 6, 9)),
    ]
    assert list(s2) == [i.start for i in inst]


def test_rdate_exdate_and_ics():
    text = (
        "DTSTART;TZID=America/New_York:20250307T090000\n"
        "RRULE:FREQ=DAILY;COUNT=3\n"
        "RDATE;TZID=America/New_York:20250320T090000\n"
        "EXDATE;TZID=America/New_York:20250308T090000"
    )
    s = occur.RecurrenceSet(text)
    assert [t.day for t in s] == [7, 9, 20]
    assert s.to_ics().splitlines()[0] == "DTSTART;TZID=America/New_York:20250307T090000"
    assert s.dtstart == dt.datetime(2025, 3, 7, 9, tzinfo=NY)
    assert "occur.RecurrenceSet(" in repr(s)


def test_text_and_codecs():
    s = occur.parse("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=10", "20260105T090000")
    assert s.to_text() == occur.rule_to_text("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH;COUNT=10")
    assert s.to_text().startswith("every 2 weeks")
    j = occur.to_jcal("FREQ=WEEKLY;BYDAY=MO,WE")
    assert occur.from_jcal(j) == "FREQ=WEEKLY;BYDAY=MO,WE"
    x = occur.to_xcal("FREQ=WEEKLY;BYDAY=MO,WE")
    assert occur.from_xcal(x) == "FREQ=WEEKLY;BYDAY=MO,WE"
    assert occur.tzdb_version()


def test_rscale():
    s = occur.parse("RSCALE=CHINESE;FREQ=YEARLY;COUNT=2", dt.date(2026, 2, 17))
    assert list(s)[0] == dt.date(2026, 2, 17)
    assert len(list(s)) == 2


def test_threads_share_a_set():
    s = occur.parse("FREQ=MINUTELY;COUNT=5000", "TZID=Europe/Berlin:20260105T090000")
    want = list(s)
    out = [None] * 4
    errors = []

    def work(i):
        try:
            out[i] = list(s)
        except Exception as e:  # pragma: no cover - reported below
            errors.append(e)

    threads = [threading.Thread(target=work, args=(i,)) for i in range(4)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert not errors
    assert all(o == want for o in out)

