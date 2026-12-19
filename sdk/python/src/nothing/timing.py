"""Experimental choreography in integer scene frames. No playback or drawing.

Compose named beats and gaps, then resolve them to keyframe pairs.

    jump = parallel(beat("rise", 12), beat("shake", 6))
    times = sequence(jump, beat("title", 8), wait(4)).at(12, by=60)
    start, full = times["title"]  # 24, 32

The end of one beat is the start of the next. The caller decides what
to animate at each boundary and how long to hold the last value.
"""

from dataclasses import dataclass
from typing import NamedTuple

__all__ = ["beat", "wait", "parallel", "sequence"]

# Leave room for the final key in Nothing's unsigned 32-bit frame count.
_LAST_KEY = 2**32 - 2


def _frames(label: str, value: int, minimum: int = 0) -> int:
    if type(value) is not int:
        raise TypeError(f"{label} must be an integer frame count")
    if not minimum <= value <= _LAST_KEY:
        raise ValueError(f"{label} must be in [{minimum}, {_LAST_KEY}] frames")
    return value


class _Span(NamedTuple):
    """One beat placed by plan.at().

    start — Scene frame where the beat begins.
    end — Scene frame where the next sequential beat can begin.
    """

    start: int
    end: int


@dataclass(frozen=True, slots=True)
class _Plan:
    """Relative timing of named beats and waits.

    duration — Total length in scene frames, including any trailing wait.
    """

    duration: int
    _spans: tuple[tuple[str, _Span], ...]

    def at(self, start: int = 0, *, by: int | None = None) -> dict[str, _Span]:
        """Return a fresh dict mapping beat names to (start, end) frame pairs.

        Supply start and by in integer scene frames. The .end key of one
        beat can be the .start of another. A finish later than the deadline
        raises ValueError. Trailing waits count.
        """
        _frames("start", start)
        end = _frames("end", start + self.duration)
        if by is not None and end > _frames("by", by):
            late = end - by
            unit = "frame" if late == 1 else "frames"
            raise ValueError(f"ends at {end}, deadline {by}, short by {late} {unit}")
        return {name: _Span(start + a, start + b) for name, (a, b) in self._spans}


def beat(name: str, frames: int) -> _Plan:
    """Return a plan for one beat of positive integer length in scene frames.

    Names must be unique within the combined plan.
    """
    if not isinstance(name, str) or not name.strip():
        raise ValueError("expected a nonempty beat name")
    return _Plan(_frames("frames", frames, 1), ((name, _Span(0, frames)),))


def wait(frames: int) -> _Plan:
    """Return a plan reserving a nonnegative integer number of frames without a named beat."""
    return _Plan(_frames("frames", frames), ())


def _compose(parts: tuple[_Plan, ...], *, together: bool) -> _Plan:
    if not parts:
        raise ValueError("expected at least one timing plan")
    duration = 0
    spans = {}
    for i, part in enumerate(parts):
        if not isinstance(part, _Plan):
            raise TypeError(f"parts[{i}] needs a plan. Use beat, wait, parallel or sequence")
        offset = 0 if together else duration
        for name, span in part.at(offset).items():
            if name in spans:
                raise ValueError(f"parts[{i}] has duplicate beat name {name!r}")
            spans[name] = span
        duration = max(duration, offset + part.duration)
    return _Plan(duration, tuple(spans.items()))


def parallel(*parts: _Plan) -> _Plan:
    """Return a plan starting all parts together and ending with the longest part."""
    return _compose(parts, together=True)


def sequence(*parts: _Plan) -> _Plan:
    """Return a plan starting each part at the previous part's end. Durations add."""
    return _compose(parts, together=False)
