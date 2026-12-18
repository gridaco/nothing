"""Private checks for editing placement bounds."""

from typing import cast

from ._properties import _integer


class _Omitted:
    def __repr__(self) -> str:
        return "<omitted>"


# A supplied edge must be a valid address, even when the other edge is set.
_OMITTED = cast(int, _Omitted())


def _check_frames(owner: str, start: int, duration: int, source_start: int) -> None:
    """Common frame limits. Each writer checks its own source and neighbours."""
    _integer(f"{owner} start in frames", start)
    _integer(f"{owner} duration in frames", duration, 1)
    _integer(f"{owner} source_start in frames", source_start)
    _integer(f"{owner} placement end", start + duration)


def _crop_frames(owner: str, left: int, right: int, start: int, end: int) -> tuple[int, int]:
    if start is _OMITTED and end is _OMITTED:
        raise TypeError(f"{owner} crop requires start= or end= or both")
    first = left if start is _OMITTED else start
    stop = right if end is _OMITTED else end
    _integer(f"{owner} crop start in frames", first)
    _integer(f"{owner} crop end in frames", stop)
    if not left <= first < stop <= right:
        raise ValueError(f"{owner} crop [{first}, {stop}) must be nonempty and inside "
                         f"[{left}, {right}). Use replace_window to extend it")
    return first, stop
