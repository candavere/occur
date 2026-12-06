# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Exceptions of the occur package (A-PD 5): one plain line as the message,
the property, rule part position and RFC reference in ``details()``."""

from typing import Any, Dict, Optional


class OccurError(ValueError):
    """Base class of every error Occur raises. A ``ValueError``."""

    def __init__(
        self, message: str, kind: str = "value", details: Optional[Dict[str, Any]] = None
    ) -> None:
        super().__init__(message)
        self.message = message
        self.kind = kind
        self._details: Dict[str, Any] = dict(details or {})

    def details(self) -> Dict[str, Any]:
        """``message`` (the full technical text), ``property``, ``position``
        (1-based rule part) and ``rfc``; a value is ``None`` when unknown."""
        d: Dict[str, Any] = {"message": self.message, "property": None, "position": None, "rfc": None}
        d.update(self._details)
        return d

    def __repr__(self) -> str:
        return f"{type(self).__name__}({self.message!r}, kind={self.kind!r}, details={self.details()!r})"


class RuleError(OccurError):
    """A malformed RRULE, or a rule part RFC 5545 forbids."""


class InvalidValueError(OccurError):
    """A malformed or mistyped DTSTART, RDATE, EXDATE, RECURRENCE-ID, UNTIL
    or VTIMEZONE value."""


class UnsupportedError(OccurError):
    """Well-formed input Occur does not support."""


class UnboundedError(OccurError):
    """The call needs a bounded set (COUNT or UNTIL), e.g. ``iter_rev``."""


class OutOfRangeError(OccurError):
    """A value past the supported range (years 1 to 9999)."""


class StepBudgetExceeded(OccurError):
    """The call needed more steps than ``step_budget`` allows. Not an end of
    the set: raise the budget to get the answer."""


class LimitExceeded(OccurError):
    """A collecting call (``between``, ``list(iter_rev())``) found more
    instances than ``limit`` (default 100,000)."""


class UsageError(OccurError):
    """A bad argument: an unknown compat preset or gap policy name."""


__all__ = [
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
