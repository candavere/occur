# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""pytest suite for the PyO3 module (ADR-0041); run by scripts/py_test.sh.
Expected values are the same hand-derived instants the Rust suites use."""
import pytest

import occur

NY_DAILY = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5"


@pytest.fixture
def daily():
    return occur.RecurrenceSet(NY_DAILY)


def test_list_shifts_the_dst_gap_instance(daily):
    # ADR-0005: 2025-03-09 02:30 does not exist in New York; Shift keeps it
    # at the offset before the gap, which reads as 03:30 EDT.
    assert daily.list() == [
        "2025-03-07T02:30:00-05:00[America/New_York]",
        "2025-03-08T02:30:00-05:00[America/New_York]",
        "2025-03-09T03:30:00-04:00[America/New_York]",
        "2025-03-10T02:30:00-04:00[America/New_York]",
        "2025-03-11T02:30:00-04:00[America/New_York]",
    ]


def test_skip_gap_policy_drops_the_gap_instance():
    # ADR-0005, ADR-0008: a skipped gap instance is not counted, so COUNT=5
    # reaches March 12.
    s = occur.RecurrenceSet(NY_DAILY, gap="skip")
    assert [t[:10] for t in s.list()] == ["2025-03-07", "2025-03-08", "2025-03-10", "2025-03-11", "2025-03-12"]


def test_unknown_gap_policy_is_rejected():
    with pytest.raises(ValueError, match="gap policy"):
        occur.RecurrenceSet(NY_DAILY, gap="fold")


def test_limit(daily):
    assert len(daily.list(2)) == 2
    assert daily.list(0) == []
    assert len(daily.instances(3)) == 3


def test_keys_are_unix_seconds_for_zoned_sets(daily):
    key, text = daily.instances(1)[0]
    # 2025-03-07T02:30-05:00 is 2025-03-07T07:30Z.
    assert key == 1741332600
    assert text.startswith("2025-03-07T02:30:00-05:00")


def test_floating_keys_are_civil_seconds():
    s = occur.RecurrenceSet("DTSTART:19700102T000000\nRRULE:FREQ=DAILY;COUNT=2")
    assert s.instances() == [(86400, "1970-01-02T00:00:00"), (172800, "1970-01-03T00:00:00")]


def test_nth_matches_iteration_and_ends_with_none(daily):
    inst = daily.instances()
    for i, pair in enumerate(inst):
        assert daily.nth(i) == pair
    assert daily.nth(len(inst)) is None


def test_between_is_half_open(daily):
    inst = daily.instances()
    assert daily.between(inst[1][0], inst[4][0]) == inst[1:4]
    assert daily.between(inst[1][0], inst[1][0]) == []
    assert daily.between(inst[4][0], inst[4][0] + 1) == [inst[4]]


def test_contains_exact_key_only(daily):
    k = daily.instances()[3][0]
    assert daily.contains(k)
    assert not daily.contains(k + 1)
    assert not daily.contains(k - 1)


def test_rdate_and_exdate():
    s = occur.RecurrenceSet(
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY;COUNT=3\n"
        "RDATE:20250110T090000\nEXDATE:20250102T090000"
    )
    assert s.list() == ["2025-01-01T09:00:00", "2025-01-03T09:00:00", "2025-01-10T09:00:00"]


def test_unbounded_set_with_limit():
    s = occur.RecurrenceSet("DTSTART:20250101T000000Z\nRRULE:FREQ=WEEKLY")
    assert s.list(3) == ["2025-01-01T00:00:00Z", "2025-01-08T00:00:00Z", "2025-01-15T00:00:00Z"]


def test_rscale_chinese_via_icu():
    s = occur.RecurrenceSet("DTSTART;VALUE=DATE:20130210\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;COUNT=2")
    assert s.list() == ["2013-02-10", "2014-01-31"]


def test_empty_secondly_rule_returns_quickly():
    # Review item 1: provably empty beyond DTSTART.
    s = occur.RecurrenceSet(
        "DTSTART;TZID=Asia/Kolkata:20140717T051512\n"
        "RRULE:FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15"
    )
    assert s.list() == ["2014-07-17T05:15:12+05:30[Asia/Kolkata]"]


@pytest.mark.parametrize("text, message", [
    ("RRULE:FREQ=DAILY", "DTSTART"),
    ("DTSTART:20250101T000000\nRRULE:FREQ=DAILY;BYMONTHDAY=32", "BYMONTHDAY"),
    ("DTSTART:20250101T000000\nRRULE:FREQ=DAILY;UNTIL=20250105T000000Z", "UNTIL"),
])
def test_invalid_input_raises_value_error(text, message):
    with pytest.raises(ValueError, match=message):
        occur.RecurrenceSet(text)


def test_jcal_round_trip():
    assert occur.to_jcal("FREQ=YEARLY;BYMONTH=10") == '{"freq":"YEARLY","bymonth":10}'
    assert occur.from_jcal('{"freq":"YEARLY","bymonth":10}') == "FREQ=YEARLY;BYMONTH=10"


def test_xcal_round_trip():
    assert occur.from_xcal("<recur><freq>DAILY</freq></recur>") == "FREQ=DAILY"
    assert occur.from_xcal(occur.to_xcal("FREQ=WEEKLY;BYDAY=MO,FR")) == "FREQ=WEEKLY;BYDAY=MO,FR"


def test_codec_errors_raise():
    with pytest.raises(ValueError):
        occur.from_jcal("not json")


def test_license_attribute():
    assert occur.__license__ == "Apache-2.0"


def test_end_reason_count_and_range_end(daily):
    # ADR-0052: the reason the set ended, or None when the limit cut it.
    assert daily.expand(10) == (daily.list(), "count")
    assert daily.expand(2)[1] is None
    s = occur.RecurrenceSet("DTSTART:99991230T000000\nRRULE:FREQ=DAILY")
    values, why = s.expand(10)
    assert len(values) == 2 and why == "range-end"
    assert s.nth_or_end(2) == (None, "range-end")
    assert daily.nth_or_end(9) == (None, "count")
    assert daily.nth_or_end(0)[1] is None


def test_tzdb_version_is_reported():
    # ADR-0053.
    v = occur.tzdb_version()
    assert len(v) == 5 and v[:4].isdigit()


def test_huge_nth_is_the_range_end():
    # F2: before the fix the WEEKLY case panicked inside the library.
    for rule in ["FREQ=WEEKLY;BYDAY=MO,WE", "FREQ=DAILY", "FREQ=SECONDLY"]:
        s = occur.RecurrenceSet("DTSTART:20260101T090000\nRRULE:" + rule)
        for n in [2**63 - 1, 2**63, 2**64 - 1, 5567833553318]:
            assert s.nth(n) is None, (rule, n)
            assert s.nth_or_end(n) == (None, "range-end"), (rule, n)
    with pytest.raises(OverflowError):
        s.nth(2**64)
    with pytest.raises(OverflowError):
        s.nth(-1)
