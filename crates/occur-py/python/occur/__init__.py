# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Occur: expand iCalendar recurrence rules (RFC 5545 RRULE, RDATE, EXDATE)
into ``datetime`` values, with a defined answer for every DST gap and
overlap. Experimental and unpublished.

Layer 1, one call (the start is required; Occur never assumes "now")::

    import occur
    for t in occur.parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"):
        print(t)

Instances are ``datetime.datetime`` (zoned: ``zoneinfo.ZoneInfo``; UTC:
``datetime.timezone.utc``; floating: naive) or ``datetime.date`` for
``VALUE=DATE`` sets. Options are keyword arguments: ``compat``, ``gap``,
``step_budget``, ``limit``, ``ignore_unknown``.

``occur.dateutil`` (and ``occur.rrule``, ``occur.rrulestr``,
``occur.rruleset``) is a drop-in for ``dateutil.rrule``.
"""

import datetime as _dt
import functools as _functools
from typing import Any, Iterator, List, NamedTuple, Optional, Tuple, Union

from . import _occur
from ._errors import (
    InvalidValueError,
    LimitExceeded,
    OccurError,
    OutOfRangeError,
    RuleError,
    StepBudgetExceeded,
    UnboundedError,
    UnsupportedError,
    UsageError,
)

from zoneinfo import ZoneInfo as _ZoneInfo
from zoneinfo import ZoneInfoNotFoundError as _ZoneInfoNotFound

DEFAULT_COLLECTION_LIMIT: int = _occur.DEFAULT_COLLECTION_LIMIT
DEFAULT_STEP_BUDGET: int = _occur.DEFAULT_STEP_BUDGET
COMPAT_PRESETS: Tuple[str, ...] = tuple(_occur.compat_names())

Instant = Union[_dt.datetime, _dt.date]
DtstartLike = Union[str, _dt.datetime, _dt.date]

_BATCH = 256
_EPOCH = _dt.datetime(1970, 1, 1)
_EPOCH_UTC = _dt.datetime(1970, 1, 1, tzinfo=_dt.timezone.utc)
_SECOND = _dt.timedelta(seconds=1)


# ---- values from Rust --------------------------------------------------


@_functools.lru_cache(maxsize=256)
def _zone(name: str) -> Optional[_dt.tzinfo]:
    try:
        return _ZoneInfo(name)
    except (_ZoneInfoNotFound, ValueError, OSError):
        return None


def _value(t: Tuple[Any, ...]) -> Instant:
    key, kind, y, mo, d, h, mi, s, off, zone = t
    if kind == "date":
        return _dt.date(y, mo, d)
    if kind == "floating":
        return _dt.datetime(y, mo, d, h, mi, s)
    if kind == "utc":
        return _dt.datetime(y, mo, d, h, mi, s, tzinfo=_dt.timezone.utc)
    tz = _zone(zone) if zone else None
    if tz is None:
        # A zone with no IANA name (from a VTIMEZONE) or one this Python
        # cannot load: the instance at its fixed offset.
        return _dt.datetime(y, mo, d, h, mi, s, tzinfo=_dt.timezone(_dt.timedelta(seconds=off)))
    want = _dt.timedelta(seconds=off)
    for fold in (0, 1):
        v = _dt.datetime(y, mo, d, h, mi, s, tzinfo=tz, fold=fold)
        if v.utcoffset() == want:
            return v
    # Python's tz database disagrees with Occur's bundled one here: keep
    # the instant, shown on Python's wall clock.
    return (_EPOCH_UTC + _dt.timedelta(seconds=key)).astimezone(tz)


# ---- values to Rust ----------------------------------------------------


def _zone_name(tz: _dt.tzinfo) -> Optional[str]:
    """The IANA name of a tzinfo, or None for UTC-like and unknown ones."""
    key = getattr(tz, "key", None)  # zoneinfo.ZoneInfo
    if isinstance(key, str) and key:
        return key
    zone = getattr(tz, "zone", None)  # pytz
    if isinstance(zone, str) and zone:
        return zone
    fn = getattr(tz, "_filename", None)  # dateutil.tz.tzfile
    if isinstance(fn, str) and fn:
        return fn.split("zoneinfo/", 1)[-1] if "zoneinfo/" in fn else fn
    return None


def _is_utc(dt: _dt.datetime) -> bool:
    tz = dt.tzinfo
    if tz is _dt.timezone.utc:
        return True
    name = _zone_name(tz) if tz is not None else None
    if name in ("UTC", "Etc/UTC", "Etc/UCT", "UCT", "Zulu", "Etc/Zulu"):
        return True
    return name is None and dt.utcoffset() == _dt.timedelta(0) and dt.tzname() in ("UTC", "UCT", "Z", "GMT")


def _stamp(dt: _dt.datetime) -> str:
    return f"{dt.year:04d}{dt.month:02d}{dt.day:02d}T{dt.hour:02d}{dt.minute:02d}{dt.second:02d}"


def _ical_value(v: DtstartLike) -> str:
    """A DTSTART-style value string (``TZID=...:``, ``...Z``, floating or
    ``VALUE=DATE:``) for a ``datetime``, a ``date`` or a string."""
    if isinstance(v, str):
        return v
    if isinstance(v, _dt.datetime):
        if v.tzinfo is None or v.utcoffset() is None:
            return _stamp(v)
        if _is_utc(v):
            return _stamp(v) + "Z"
        name = _zone_name(v.tzinfo)
        if name is None:
            raise UsageError(
                f"unsupported tzinfo {v.tzinfo!r}: use zoneinfo.ZoneInfo or datetime.timezone.utc",
                "usage",
            )
        return f"TZID={name}:{_stamp(v)}"
    if isinstance(v, _dt.date):
        return f"VALUE=DATE:{v.year:04d}{v.month:02d}{v.day:02d}"
    raise TypeError(f"expected str, datetime.datetime or datetime.date, not {type(v).__name__}")


def _key(kind: str, v: Instant) -> Tuple[int, bool]:
    """The key of a query value for a set of this kind, and whether it had
    a fraction of a second."""
    if isinstance(v, _dt.datetime):
        aware = v.tzinfo is not None and v.utcoffset() is not None
        if aware != (kind in ("utc", "zoned")):
            raise TypeError("can't compare offset-naive and offset-aware datetimes")
        if aware:
            return (v - _EPOCH_UTC) // _SECOND, v.microsecond != 0
        return (v - _EPOCH) // _SECOND, v.microsecond != 0
    if isinstance(v, _dt.date):
        if kind in ("utc", "zoned"):
            raise TypeError("can't compare datetime.date to an offset-aware set")
        return (v - _dt.date(1970, 1, 1)).days * 86400, False
    raise TypeError(f"expected datetime.datetime or datetime.date, not {type(v).__name__}")


# ---- the public API ----------------------------------------------------


class Instance(NamedTuple):
    """One member of a set: when it starts, and the RECURRENCE-ID (its
    start before any override)."""

    start: Instant
    recurrence_id: Instant


class Override(NamedTuple):
    """A rescheduled (``start``) or cancelled (``start is None``) instance."""

    recurrence_id: Instant
    start: Optional[Instant]
    this_and_future: bool


def _batches(it: Any, convert: Any) -> Iterator[Any]:
    while True:
        batch = it.next_batch(_BATCH)
        for t in batch:
            yield convert(t)
        if len(batch) < _BATCH:
            return


class RecurrenceSet:
    """A recurrence set: DTSTART, RRULE, RDATE, EXDATE (and VTIMEZONE)
    content lines, plus overrides.

    Keyword options: ``compat`` (a preset name, see ``COMPAT_PRESETS``),
    ``gap`` (``"shift"``, the default, or ``"skip"``), ``step_budget``,
    ``limit`` (the most instances ``between`` returns before it raises
    ``LimitExceeded``; default ``DEFAULT_COLLECTION_LIMIT``) and
    ``ignore_unknown``.
    """

    __slots__ = ("_s",)

    def __init__(
        self,
        text: str,
        *,
        compat: Optional[str] = None,
        gap: Optional[str] = None,
        step_budget: Optional[int] = None,
        limit: Optional[int] = None,
        ignore_unknown: bool = False,
    ) -> None:
        self._s = _occur._Set.parse(text, compat, gap, step_budget, limit, ignore_unknown)

    @classmethod
    def _wrap(cls, s: Any) -> "RecurrenceSet":
        obj = cls.__new__(cls)
        obj._s = s
        return obj

    def __iter__(self) -> Iterator[Instant]:
        return _batches(self._s.iter(), _value)

    def iter_rev(self) -> Iterator[Instant]:
        """The set in descending order. Needs COUNT or UNTIL on every RRULE
        (else ``UnboundedError``)."""
        return _batches(self._s.iter_rev(), _value)

    def instances(self) -> Iterator[Instance]:
        """The set in order, each with its RECURRENCE-ID."""
        return _batches(self._s.instances(), lambda p: Instance(_value(p[0]), _value(p[1])))

    def after(self, dt: Instant, inc: bool = False) -> Optional[Instant]:
        """The first instance after ``dt`` (at or after it with ``inc``)."""
        k, frac = _key(self._s.kind, dt)
        t = self._s.after(k, inc and not frac)
        return None if t is None else _value(t)

    def before(self, dt: Instant, inc: bool = False) -> Optional[Instant]:
        """The last instance before ``dt`` (at or before it with ``inc``)."""
        k, frac = _key(self._s.kind, dt)
        t = self._s.before(k, inc or frac)
        return None if t is None else _value(t)

    def between(self, after: Instant, before: Instant, inc: bool = False) -> List[Instant]:
        """The instances strictly between ``after`` and ``before`` (or
        including them with ``inc``), as python-dateutil's ``between``.
        Raises ``LimitExceeded`` past ``limit`` instances."""
        lo, lo_frac = _key(self._s.kind, after)
        hi, hi_frac = _key(self._s.kind, before)
        lo = lo if (inc and not lo_frac) else lo + 1
        hi = hi + 1 if (inc or hi_frac) else hi
        if hi <= lo:
            return []
        return [_value(t) for t in self._s.between_half_open(lo, hi)]

    def nth(self, n: int) -> Optional[Instant]:
        """The ``n``-th instance (0-based), or ``None`` past the end."""
        t = self._s.nth(n)
        return None if t is None else _value(t)

    def nth_or_end(self, n: int) -> Tuple[Optional[Instant], Optional[str]]:
        """``(instance, None)``, or ``(None, reason)`` when the set ends
        first: ``count``, ``until``, ``range-end``, ``empty-span``,
        ``exhausted`` or ``beyond-count``."""
        t, why = self._s.nth_or_end(n)
        return (None if t is None else _value(t)), why

    def end_reason(self) -> str:
        """Why the set ends (within the step budget)."""
        return str(self._s.end_reason())

    def __contains__(self, dt: object) -> bool:
        if not isinstance(dt, _dt.date):
            return False
        try:
            k, frac = _key(self._s.kind, dt)
        except TypeError:
            return False
        if isinstance(dt, _dt.datetime) and self._s.kind == "date":
            if dt.time() != _dt.time(0):
                return False
        return not frac and bool(self._s.contains(k))

    def with_override(
        self,
        recurrence_id: DtstartLike,
        start: Optional[DtstartLike] = None,
        *,
        this_and_future: bool = False,
    ) -> "RecurrenceSet":
        """A copy with an override: the instance at ``recurrence_id`` moves
        to ``start``, or is cancelled when ``start`` is ``None``."""
        s = self._s.with_override(
            _ical_value(recurrence_id),
            None if start is None else _ical_value(start),
            this_and_future,
        )
        return RecurrenceSet._wrap(s)

    @property
    def overrides(self) -> List[Override]:
        """The overrides, in the order they were added."""
        return [
            Override(_value(r), None if s is None else _value(s), bool(f))
            for (r, s, f) in self._s.overrides()
        ]

    @property
    def dtstart(self) -> Instant:
        return _value(self._s.dtstart())

    @property
    def compat(self) -> str:
        """The compatibility preset name (``strict`` by default)."""
        return str(self._s.compat)

    @property
    def step_budget(self) -> int:
        return int(self._s.step_budget)

    @property
    def limit(self) -> int:
        return int(self._s.limit)

    def to_text(self) -> str:
        """The RRULEs in English (English only; the wording may change)."""
        return "; ".join(self._s.to_text())

    def to_ics(self) -> str:
        """The set as content lines (DTSTART, RRULE, RDATE, EXDATE)."""
        return "\n".join(self._s.to_ics_lines())

    def __repr__(self) -> str:
        try:
            body = self.to_ics()
        except OccurError:
            body = "?"
        return f"occur.RecurrenceSet({body!r}, compat={self.compat!r})"


def parse(
    rule: str,
    dtstart: DtstartLike,
    *,
    compat: Optional[str] = None,
    gap: Optional[str] = None,
    step_budget: Optional[int] = None,
    limit: Optional[int] = None,
    ignore_unknown: bool = False,
) -> RecurrenceSet:
    """Layer 1: one RRULE value and its start. ``dtstart`` is required: a
    DTSTART value string (``"20260105T090000"``, ``"20260105T090000Z"``,
    ``"TZID=Europe/Berlin:20260105T090000"``, ``"VALUE=DATE:20260105"``),
    a ``datetime`` (naive: floating; ``ZoneInfo``: zoned; UTC) or a
    ``date``. Iterate the result for the instances."""
    if dtstart is None:
        raise TypeError("parse() needs a dtstart; Occur never assumes one")
    s = _occur._Set.from_rule(rule, _ical_value(dtstart), compat, gap, step_budget, limit, ignore_unknown)
    return RecurrenceSet._wrap(s)


def rule_to_text(rule: str) -> str:
    """An RRULE value in English (English only; the wording may change)."""
    return str(_occur.rule_to_text(rule))


def to_jcal(rule: str) -> str:
    """The jCal (RFC 7265) JSON of an RRULE value."""
    return str(_occur.to_jcal(rule))


def from_jcal(json: str) -> str:
    """An RRULE value from its jCal JSON."""
    return str(_occur.from_jcal(json))


def to_xcal(rule: str) -> str:
    """The xCal (RFC 6321) XML of an RRULE value."""
    return str(_occur.to_xcal(rule))


def from_xcal(xml: str) -> str:
    """An RRULE value from its xCal XML."""
    return str(_occur.from_xcal(xml))


def tzdb_version() -> str:
    """The IANA tz database version bundled into Occur (expansion uses it;
    the ``ZoneInfo`` objects returned use Python's own)."""
    return str(_occur.tzdb_version())


from .dateutil import rrule, rruleset, rrulestr  # noqa: E402

__license__ = "Apache-2.0"

__all__ = [
    "parse",
    "RecurrenceSet",
    "Instance",
    "Override",
    "rrule",
    "rruleset",
    "rrulestr",
    "rule_to_text",
    "to_jcal",
    "from_jcal",
    "to_xcal",
    "from_xcal",
    "tzdb_version",
    "COMPAT_PRESETS",
    "DEFAULT_COLLECTION_LIMIT",
    "DEFAULT_STEP_BUDGET",
    "OccurError",
    "RuleError",
    "InvalidValueError",
    "UnsupportedError",
    "UnboundedError",
    "OutOfRangeError",
    "StepBudgetExceeded",
    "LimitExceeded",
    "UsageError",
]
