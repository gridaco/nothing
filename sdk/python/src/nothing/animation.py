"""Exact addresses and easing for property tracks and actions (experimental).

Use integers for frames. Use seconds(1, 2) for half a second at any fps.
Pass ease=[Spline(.4, 0, .8, 1), "hold"] to animate a three-key property.
"""

from __future__ import annotations

from dataclasses import dataclass
from fractions import Fraction
from typing import Literal

from ._source import _positive


__all__ = ["seconds", "Spline"]


@dataclass(frozen=True, slots=True)
class _Seconds:
    """Exact time created by seconds().

    value — Nonnegative number of seconds as a Fraction.
    """

    value: Fraction

    def __post_init__(self) -> None:
        if type(self.value) is not Fraction:
            raise TypeError("the exact value of seconds must be a Fraction")
        if self.value < 0:
            raise ValueError("seconds must be nonnegative")

    def __str__(self) -> str:
        return f"{self.value}s"

    def frame(self, *, fps: int | Fraction) -> int:
        """Return an exact frame address. Keep seconds for a cue between frames."""
        _positive("fps", fps)
        position = self.value * fps
        if position.denominator != 1:
            raise ValueError(f"{self} falls between frames at {fps} fps ({position}). Keep the cue in seconds")
        return position.numerator


def seconds(value: int | Fraction, denominator: int = 1) -> _Seconds:
    """Mark a nonnegative duration or instant in seconds, e.g. seconds(1001, 30000)."""
    if type(value) not in (int, Fraction) or type(denominator) is not int:
        raise TypeError("seconds needs an int or Fraction and an integer denominator")
    if denominator <= 0:
        raise ValueError("the denominator of seconds must be positive")
    return _Seconds(Fraction(value, denominator))


@dataclass(frozen=True, slots=True)
class Spline:
    """One outgoing cubic Bézier curve. All four coordinates must be in [0, 1].

    x1 — Time fraction of the first control point.
    y1 — Progress fraction of the first control point.
    x2 — Time fraction of the second control point.
    y2 — Progress fraction of the second control point.
    """

    x1: float
    y1: float
    x2: float
    y2: float

    def __post_init__(self) -> None:
        for name in ("x1", "y1", "x2", "y2"):
            value = getattr(self, name)
            if type(value) not in (float, int):
                raise TypeError(f"Spline {name} must be an int or float")
            if not 0 <= value <= 1:
                raise ValueError(f"Spline {name} must be in [0, 1]")


_Address = int | _Seconds
_Ease = Literal["hold", "linear"] | Spline
