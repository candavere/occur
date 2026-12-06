# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""A drop-in for ``dateutil.rrule``: ``rrule``, ``rruleset``, ``rrulestr``,
the frequency constants and the weekdays, expanded by Occur.

Change ``from dateutil.rrule import rrule, DAILY`` to
``from occur.dateutil import rrule, DAILY``. The objects iterate, index,
slice and answer ``before``, ``after``, ``between``, ``xafter``, ``count``
and ``in`` as python-dateutil's do, with python-dateutil's conventions
(the ``dateutil`` compat preset: a DTSTART the rule does not match is not
an instance, EXRULE is accepted, several RRULEs are a union).

Where it differs (docs/incompatibilities.md, "python-dateutil"):

- ``dtstart`` is required. python-dateutil defaults it to the current
  time; Occur never assumes a start.
- Zoned instances carry ``zoneinfo.ZoneInfo`` (or ``datetime.timezone.utc``)
  whatever tzinfo the start had; they are the same instants. A tzinfo with
  no IANA name (a fixed offset other than UTC) is rejected.
- DST gaps follow Occur's ``gap`` policy (``"shift"`` by default).
- Rules RFC 5545 forbids (for example BYWEEKNO with MONTHLY, or an ordinal
  BYDAY with DAILY) raise ``occur.RuleError``; python-dateutil accepts
  some of them.
- ``byeaster`` is not supported; ``rrulestr``'s ``ignoretz``, ``tzids`` and
  ``tzinfos`` are not supported (TZIDs are read from Occur's bundled tz
  database).
- All rules of one ``rruleset`` share one DTSTART (Occur's sets have one).
"""

import datetime as _dt
import itertools as _it
import re as _re
from typing import Any, Dict, Iterable, Iterator, List, Optional, Sequence, Union, cast

from . import RecurrenceSet, UnsupportedError, UsageError, _ical_value, _stamp

YEARLY, MONTHLY, WEEKLY, DAILY, HOURLY, MINUTELY, SECONDLY = range(7)
FREQNAMES = ["YEARLY", "MONTHLY", "WEEKLY", "DAILY", "HOURLY", "MINUTELY", "SECONDLY"]

_DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]

Instant = Union[_dt.datetime, _dt.date]
IntOrSeq = Union[int, Sequence[int], None]


class weekday:
    """A weekday, optionally with an ordinal: ``MO``, ``MO(+1)``, ``FR(-1)``."""

    __slots__ = ("weekday", "n")

    def __init__(self, wkday: int, n: Optional[int] = None) -> None:
        if n == 0:
            raise ValueError("Can't create weekday with n==0")
        self.weekday = wkday
        self.n = n

    def __call__(self, n: Optional[int]) -> "weekday":
        if n == self.n:
            return self
        return weekday(self.weekday, n)

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, weekday):
            return NotImplemented
        return self.weekday == other.weekday and self.n == other.n

    def __hash__(self) -> int:
        return hash((self.weekday, self.n))

    def __repr__(self) -> str:
        s = _DAYS[self.weekday]
        return s if not self.n else f"{s}({self.n:+d})"


MO, TU, WE, TH, FR, SA, SU = (weekday(i) for i in range(7))


def _ints(name: str, v: IntOrSeq) -> Optional[str]:
    if v is None:
        return None
    seq: Iterable[int] = (v,) if isinstance(v, int) else v
    items = [str(int(x)) for x in seq]
    return f"{name}={','.join(items)}" if items else None


def _day(d: Any) -> str:
    # Any weekday object (python-dateutil's too) has .weekday and .n.
    if not isinstance(d, int) and hasattr(d, "weekday"):
        wd, n = int(d.weekday), getattr(d, "n", None)
        return f"{n:+d}{_DAYS[wd]}" if n else _DAYS[wd]
    return _DAYS[int(d)]


def _as_datetime(v: Instant) -> _dt.datetime:
    # python-dateutil turns a date into midnight of that day.
    if isinstance(v, _dt.datetime):
        return v.replace(microsecond=0)
    if isinstance(v, _dt.date):
        return _dt.datetime(v.year, v.month, v.day)
    raise TypeError(f"expected datetime.datetime or datetime.date, not {type(v).__name__}")


def _list_value(v: Instant) -> str:
    """An RDATE or EXDATE value: UTC for an aware datetime (the same
    instant), floating for a naive one."""
    d = _as_datetime(v)
    if d.tzinfo is not None and d.utcoffset() is not None:
        return _stamp(d.astimezone(_dt.timezone.utc)) + "Z"
    return _stamp(d)


class rrulebase:
    """What ``rrule`` and ``rruleset`` share: iteration and the queries."""

    def __init__(
        self,
        cache: bool = False,
        *,
        compat: str = "dateutil",
        gap: Optional[str] = None,
        step_budget: Optional[int] = None,
        limit: Optional[int] = None,
    ) -> None:
        self._compat = compat
        self._gap = gap
        self._step_budget = step_budget
        self._limit = limit
        self._built: Optional[RecurrenceSet] = None

    def _text(self) -> str:
        raise NotImplementedError

    def _set(self) -> RecurrenceSet:
        if self._built is None:
            self._built = RecurrenceSet(
                self._text(),
                compat=self._compat,
                gap=self._gap,
                step_budget=self._step_budget,
                limit=self._limit,
            )
        return self._built

    def _invalidate(self) -> None:
        self._built = None

    def __iter__(self) -> Iterator[Instant]:
        return iter(self._set())

    def __contains__(self, item: object) -> bool:
        return item in self._set()

    def __getitem__(self, item: Union[int, slice]) -> Any:
        if isinstance(item, slice):
            start, stop, step = item.start, item.stop, item.step
            if (start or 0) >= 0 and stop is not None and stop >= 0 and (step or 1) > 0:
                return list(_it.islice(self, start, stop, step))
            return list(self)[item]
        if item >= 0:
            v = self._set().nth(item)
            if v is None:
                raise IndexError(item)
            return v
        for i, v in enumerate(self._set().iter_rev()):
            if i == -item - 1:
                return v
        raise IndexError(item)

    def count(self) -> int:
        """The number of instances (iterates the whole set)."""
        return sum(1 for _ in self)

    def before(self, dt: Instant, inc: bool = False) -> Optional[Instant]:
        return self._set().before(dt, inc)

    def after(self, dt: Instant, inc: bool = False) -> Optional[Instant]:
        return self._set().after(dt, inc)

    def xafter(self, dt: Instant, count: Optional[int] = None, inc: bool = False) -> Iterator[Instant]:
        """Instances after ``dt`` (at or after with ``inc``), at most
        ``count`` of them."""
        s = self._set()
        n = 0
        cur = s.after(dt, inc)
        while cur is not None and (count is None or n < count):
            yield cur
            n += 1
            cur = s.after(cur, False)

    def between(self, after: Instant, before: Instant, inc: bool = False, count: int = 1) -> List[Instant]:
        return self._set().between(after, before, inc)


class rrule(rrulebase):
    """python-dateutil's ``rrule``. ``dtstart`` is required."""

    def __init__(
        self,
        freq: int,
        dtstart: Optional[Instant] = None,
        interval: int = 1,
        wkst: Union[int, weekday, None] = None,
        count: Optional[int] = None,
        until: Optional[Instant] = None,
        bysetpos: IntOrSeq = None,
        bymonth: IntOrSeq = None,
        bymonthday: IntOrSeq = None,
        byyearday: IntOrSeq = None,
        byeaster: IntOrSeq = None,
        byweekno: IntOrSeq = None,
        byweekday: Union[int, weekday, Sequence[Union[int, weekday]], None] = None,
        byhour: IntOrSeq = None,
        byminute: IntOrSeq = None,
        bysecond: IntOrSeq = None,
        cache: bool = False,
        *,
        compat: str = "dateutil",
        gap: Optional[str] = None,
        step_budget: Optional[int] = None,
        limit: Optional[int] = None,
    ) -> None:
        super().__init__(cache, compat=compat, gap=gap, step_budget=step_budget, limit=limit)
        if dtstart is None:
            raise TypeError("rrule() needs dtstart; Occur never assumes the current time")
        if byeaster is not None:
            raise UnsupportedError("byeaster is not supported (it is not part of RFC 5545)", "unsupported")
        self._kwargs: Dict[str, Any] = dict(
            freq=freq,
            dtstart=dtstart,
            interval=interval,
            wkst=wkst,
            count=count,
            until=until,
            bysetpos=bysetpos,
            bymonth=bymonth,
            bymonthday=bymonthday,
            byyearday=byyearday,
            byweekno=byweekno,
            byweekday=byweekday,
            byhour=byhour,
            byminute=byminute,
            bysecond=bysecond,
        )
        self._dtstart = _as_datetime(dtstart)
        parts = [f"FREQ={FREQNAMES[freq]}"]
        if interval != 1:
            parts.append(f"INTERVAL={int(interval)}")
        if wkst is not None:
            parts.append(f"WKST={_day(wkst)}")
        if count is not None:
            parts.append(f"COUNT={int(count)}")
        if until is not None:
            u = _as_datetime(until)
            aware_start = self._dtstart.tzinfo is not None
            aware_until = u.tzinfo is not None
            if aware_start != aware_until:
                raise ValueError("RRULE UNTIL values must be specified in UTC when DTSTART is timezone-aware")
            parts.append("UNTIL=" + (_stamp(u.astimezone(_dt.timezone.utc)) + "Z" if aware_until else _stamp(u)))
        for name, v in (
            ("BYSETPOS", bysetpos),
            ("BYMONTH", bymonth),
            ("BYMONTHDAY", bymonthday),
            ("BYYEARDAY", byyearday),
            ("BYWEEKNO", byweekno),
        ):
            p = _ints(name, v)
            if p:
                parts.append(p)
        if byweekday is not None:
            days: List[Any] = []
            if isinstance(byweekday, int) or hasattr(byweekday, "weekday"):
                days.append(byweekday)
            else:
                days.extend(cast(Sequence[Any], byweekday))
            if days:
                parts.append("BYDAY=" + ",".join(_day(d) for d in days))
        for name, v in (("BYHOUR", byhour), ("BYMINUTE", byminute), ("BYSECOND", bysecond)):
            p = _ints(name, v)
            if p:
                parts.append(p)
        self._rule = ";".join(parts)
        # The DTSTART line now, so an unusable tzinfo raises here.
        self._lines: Optional[str] = f"DTSTART{_dtstart_line(self._dtstart)}\nRRULE:{self._rule}"

    @classmethod
    def _from_lines(cls, lines: str, rule: str, **opts: Any) -> "rrule":
        obj = cls.__new__(cls)
        rrulebase.__init__(obj, **opts)
        obj._kwargs = {}
        obj._rule = rule
        obj._lines = lines
        obj._dtstart = None  # type: ignore[assignment]
        return obj

    def _text(self) -> str:
        assert self._lines is not None
        return self._lines

    def replace(self, **kwargs: Any) -> "rrule":
        """A copy with some arguments changed (python-dateutil's
        ``replace``)."""
        if not self._kwargs:
            raise UsageError("replace() needs an rrule built from arguments, not from rrulestr()", "usage")
        new = dict(self._kwargs)
        new.update(kwargs)
        return rrule(
            compat=self._compat,
            gap=self._gap,
            step_budget=self._step_budget,
            limit=self._limit,
            **new,
        )

    def __str__(self) -> str:
        return self._text()


_rrule_t = rrule


def _dtstart_line(d: Instant) -> str:
    """``:value`` or ``;TZID=...:value`` / ``;VALUE=DATE:value``."""
    v = _ical_value(d)
    return (";" + v) if "=" in v.split(":", 1)[0] and ":" in v else (":" + v)


class rruleset(rrulebase):
    """python-dateutil's ``rruleset``: RRULEs, RDATEs, EXRULEs and EXDATEs.
    Its RRULEs and EXRULEs share one DTSTART."""

    def __init__(
        self,
        cache: bool = False,
        *,
        compat: str = "dateutil",
        gap: Optional[str] = None,
        step_budget: Optional[int] = None,
        limit: Optional[int] = None,
    ) -> None:
        super().__init__(cache, compat=compat, gap=gap, step_budget=step_budget, limit=limit)
        self._rrule: List[_rrule_t] = []
        self._rdate: List[Instant] = []
        self._exrule: List[_rrule_t] = []
        self._exdate: List[Instant] = []
        self._base: Optional[str] = None

    def rrule(self, rrule: "_rrule_t") -> None:
        self._rrule.append(rrule)
        self._invalidate()

    def rdate(self, rdate: Instant) -> None:
        self._rdate.append(rdate)
        self._invalidate()

    def exrule(self, exrule: "_rrule_t") -> None:
        self._exrule.append(exrule)
        self._invalidate()

    def exdate(self, exdate: Instant) -> None:
        self._exdate.append(exdate)
        self._invalidate()

    def _text(self) -> str:
        lines: List[str] = []
        if self._base is not None:
            lines.append(self._base)
        else:
            starts = {r._text().split("\n", 1)[0] for r in self._rrule + self._exrule}
            if len(starts) > 1:
                raise UsageError(
                    "the RRULEs and EXRULEs of an occur rruleset must share one dtstart",
                    "usage",
                )
            if starts:
                lines.append(starts.pop())
            elif self._rdate:
                first = min(_as_datetime(v) for v in self._rdate)
                lines.append(f"DTSTART{_dtstart_line(first)}")
            else:
                # Nothing to expand: a start no rule matches, excluded.
                lines.append("DTSTART:19700101T000000")
                lines.append("EXDATE:19700101T000000")
        lines += [f"RRULE:{r._rule}" for r in self._rrule]
        lines += [f"EXRULE:{r._rule}" for r in self._exrule]
        lines += [f"RDATE:{_list_value(v)}" for v in self._rdate]
        lines += [f"EXDATE:{_list_value(v)}" for v in self._exdate]
        return "\n".join(lines)


def _unfold(s: str) -> List[str]:
    out: List[str] = []
    for line in s.splitlines():
        if line[:1] in (" ", "\t") and out:
            out[-1] += line[1:]
        elif line.strip():
            out.append(line.strip())
    return out


def rrulestr(
    s: str,
    *,
    dtstart: Optional[Instant] = None,
    cache: bool = False,
    unfold: bool = False,
    forceset: bool = False,
    compatible: bool = False,
    ignoretz: bool = False,
    tzids: Any = None,
    tzinfos: Any = None,
    compat: str = "dateutil",
    gap: Optional[str] = None,
    step_budget: Optional[int] = None,
    limit: Optional[int] = None,
) -> Union[rrule, rruleset]:
    """python-dateutil's ``rrulestr``: an ``rrule`` for a single RRULE, an
    ``rruleset`` otherwise (or always with ``forceset``). A DTSTART line in
    ``s`` wins over the ``dtstart`` argument; one of them is required."""
    if ignoretz or tzids is not None or tzinfos is not None:
        raise UnsupportedError(
            "ignoretz, tzids and tzinfos are not supported; TZIDs are read from Occur's bundled tz database",
            "unsupported",
        )
    if compatible:
        forceset = unfold = True
    opts: Dict[str, Any] = dict(compat=compat, gap=gap, step_budget=step_budget, limit=limit)
    lines = _unfold(s.strip())
    if not lines:
        raise ValueError("empty string")
    known = ("DTSTART", "RRULE", "RDATE", "EXRULE", "EXDATE")
    named: List[str] = []
    for line in lines:
        head = _re.split("[;:]", line, maxsplit=1)[0].upper()
        named.append(line if head in known else "RRULE:" + line)
    heads = [ln.split(":", 1)[0].split(";", 1)[0].upper() for ln in named]
    if "DTSTART" not in heads:
        if dtstart is None:
            raise TypeError("rrulestr() needs a DTSTART line or dtstart=; Occur never assumes the current time")
        named.insert(0, f"DTSTART{_dtstart_line(_as_datetime(dtstart))}")
        heads.insert(0, "DTSTART")
    text = "\n".join(named)
    single = heads.count("RRULE") == 1 and set(heads) <= {"DTSTART", "RRULE"}
    if single and not forceset:
        rule = named[heads.index("RRULE")].split(":", 1)[1]
        r = rrule._from_lines(text, rule, **opts)
        r._set()  # parse now, so a bad rule raises here as in python-dateutil
        return r
    rs = rruleset(**opts)
    rs._base = text
    rs._set()
    return rs


__all__ = [
    "rrule",
    "rruleset",
    "rrulestr",
    "rrulebase",
    "weekday",
    "YEARLY",
    "MONTHLY",
    "WEEKLY",
    "DAILY",
    "HOURLY",
    "MINUTELY",
    "SECONDLY",
    "FREQNAMES",
    "MO",
    "TU",
    "WE",
    "TH",
    "FR",
    "SA",
    "SU",
]
