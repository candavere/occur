# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Type stubs of the occur package (end state, build step 6). Checked with
# mypy and pyright by crates/occur-py/tests/typecheck_sample.py.
import datetime
from typing import Any, Iterator, List, NamedTuple, Optional, Tuple, Union

from ._errors import InvalidValueError as InvalidValueError
from ._errors import LimitExceeded as LimitExceeded
from ._errors import OccurError as OccurError
from ._errors import OutOfRangeError as OutOfRangeError
from ._errors import RuleError as RuleError
from ._errors import StepBudgetExceeded as StepBudgetExceeded
from ._errors import UnboundedError as UnboundedError
from ._errors import UnsupportedError as UnsupportedError
from ._errors import UsageError as UsageError
from .dateutil import rrule as rrule
from .dateutil import rruleset as rruleset
from .dateutil import rrulestr as rrulestr

Instant = Union[datetime.datetime, datetime.date]
DtstartLike = Union[str, datetime.datetime, datetime.date]

DEFAULT_COLLECTION_LIMIT: int
DEFAULT_STEP_BUDGET: int
COMPAT_PRESETS: Tuple[str, ...]
__license__: str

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

class Instance(NamedTuple):
    start: Instant
    recurrence_id: Instant

class Override(NamedTuple):
    recurrence_id: Instant
    start: Optional[Instant]
    this_and_future: bool

class RecurrenceSet:
    def __init__(
        self,
        text: str,
        *,
        compat: Optional[str] = ...,
        gap: Optional[str] = ...,
        step_budget: Optional[int] = ...,
        limit: Optional[int] = ...,
        ignore_unknown: bool = ...,
    ) -> None: ...
    def __iter__(self) -> Iterator[Instant]: ...
    def iter_rev(self) -> Iterator[Instant]: ...
    def instances(self) -> Iterator[Instance]: ...
    def after(self, dt: Instant, inc: bool = ...) -> Optional[Instant]: ...
    def before(self, dt: Instant, inc: bool = ...) -> Optional[Instant]: ...
    def between(self, after: Instant, before: Instant, inc: bool = ...) -> List[Instant]: ...
    def nth(self, n: int) -> Optional[Instant]: ...
    def nth_or_end(self, n: int) -> Tuple[Optional[Instant], Optional[str]]: ...
    def end_reason(self) -> str: ...
    def __contains__(self, dt: object) -> bool: ...
    def with_override(
        self,
        recurrence_id: DtstartLike,
        start: Optional[DtstartLike] = ...,
        *,
        this_and_future: bool = ...,
    ) -> RecurrenceSet: ...
    @property
    def overrides(self) -> List[Override]: ...
    @property
    def dtstart(self) -> Instant: ...
    @property
    def compat(self) -> str: ...
    @property
    def step_budget(self) -> int: ...
    @property
    def limit(self) -> int: ...
    def to_text(self) -> str: ...
    def to_ics(self) -> str: ...

def parse(
    rule: str,
    dtstart: DtstartLike,
    *,
    compat: Optional[str] = ...,
    gap: Optional[str] = ...,
    step_budget: Optional[int] = ...,
    limit: Optional[int] = ...,
    ignore_unknown: bool = ...,
) -> RecurrenceSet: ...
def rule_to_text(rule: str) -> str: ...
def to_jcal(rule: str) -> str: ...
def from_jcal(json: str) -> str: ...
def to_xcal(rule: str) -> str: ...
def from_xcal(xml: str) -> str: ...
def tzdb_version() -> str: ...

# Used by occur.dateutil.
def _ical_value(v: DtstartLike) -> str: ...
def _stamp(dt: datetime.datetime) -> str: ...
def _key(kind: str, v: Instant) -> Tuple[int, bool]: ...
def _value(t: Tuple[Any, ...]) -> Instant: ...
def _zone_name(tz: datetime.tzinfo) -> Optional[str]: ...
