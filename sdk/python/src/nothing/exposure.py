"""Experimental exposure sheets for static drawings or source addresses.

    sheet = Sheet([("A", 2), ("B", 5), ("C", 1)])
    assert sheet.at(3) == "B"
    assert sheet.spans(start=3) == ((3, 4, "B"), (7, 1, "C"))

All frames are local to the sheet. Cutting into a hold keeps its remaining
frames. Start a new sheet at the cut to start a fresh hold.
"""

from bisect import bisect_right
from collections.abc import Iterable
from typing import Generic, TypeVar, cast

from ._batches import _ROW_EXCLUSIONS, _pair_values

__all__ = ["Sheet"]

_Cel = TypeVar("_Cel")


class Sheet(Generic[_Cel]):
    """Build a sheet of ordered (cel, positive integer frame count) pairs from frame zero.

    Give each pair as a list or tuple. The sheet reads an ordered stream
    once, stopping at the first invalid pair. Save the rows first for retries.
    Repeated entries stay separate. The sheet keeps each original cel
    reference without sampling or freezing it.
    """

    def __init__(self, exposures: Iterable[tuple[_Cel, int]]):
        if isinstance(exposures, _ROW_EXCLUSIONS):
            raise TypeError("exposures must be an ordered iterable of (cel, frames) pairs")
        cels = []
        ends = []
        total = 0
        for index, pair in enumerate(exposures):
            cel, frames = _pair_values(f"(cel, frames) pair at index {index}", pair)
            if type(frames) is not int:
                raise TypeError(f"frames at index {index} must be an integer")
            if frames <= 0:
                raise ValueError(f"frames at index {index} must be positive")
            total += frames
            cels.append(cast(_Cel, cel))
            ends.append(total)
        if not ends:
            raise ValueError("supply at least one exposure")
        self._cels = tuple(cels)
        self._ends = tuple(ends)

    @property
    def duration(self) -> int:
        """Total frame count, also the exclusive end of the sheet."""
        return self._ends[-1]

    def _index(self, name: str, frame: int) -> int:
        if type(frame) is not int:
            raise TypeError(f"{name} must be an integer")
        if not 0 <= frame < self.duration:
            raise ValueError(f"{name} must be in [0, {self.duration})")
        return bisect_right(self._ends, frame)

    def at(self, frame: int) -> _Cel:
        """Return the cel at an integer sheet frame in [0, duration). Seek in any order."""
        return self._cels[self._index("frame", frame)]

    def spans(
        self, *, start: int = 0, end: int | None = None
    ) -> tuple[tuple[int, int, _Cel], ...]:
        """Return a tuple of (start, duration, cel) triples clipped to [start, end).

        Starts stay in sheet frames. Omit end to use the rest of the sheet.
        The window must contain at least one frame and fit within the sheet.
        """
        index = self._index("start", start)
        if end is None:
            end = self.duration
        if type(end) is not int:
            raise TypeError("end must be an integer")
        if not start < end <= self.duration:
            raise ValueError(f"end must be after start and at most {self.duration}")
        spans = []
        while start < end:
            stop = min(self._ends[index], end)
            spans.append((start, stop - start, self._cels[index]))
            start = stop
            index += 1
        return tuple(spans)
