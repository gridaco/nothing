"""Experimental helpers for polylines, timed layers and words.

Names and behavior may change. Only the drawing goes into NCF.
For layers and words, times are integer scene frames. Intervals include
start and exclude end.
"""

from collections.abc import Iterable, Sequence
from itertools import pairwise
from math import hypot
from typing import NamedTuple

from ._batches import _ROW_EXCLUSIONS, _batch, _item, _pair_values, _snapshot
from ._geometry import _Container, _Group, _Span, _Text
from ._properties import _Point, _Points, _color, _pair

__all__ = ["during", "Word", "pages", "cue", "vertex_progress"]


def vertex_progress(points: _Points) -> tuple[float, ...]:
    """Return the fraction of local distance at each vertex of an open polyline.

    Supply a list or tuple of (x, y) pairs as for Scene.polyline. Each pair
    is a list or tuple of numbers. At least two positions must differ.
    Consecutive repeats keep the same fraction.
    Pair these values with your own times for stroke.end and tip.along.
    Recompute after edits. This measures only the supplied straight segments.
    """
    distances = [0.0]
    previous = None
    for i, row in enumerate(_batch("points", points, form="(x, y) pairs")):
        point = _pair_values(f"points[{i}] (x, y)", row)
        _pair((f"points[{i}].x", f"points[{i}].y"), point)
        if previous is not None:
            distances.append(distances[-1] + hypot(point[0] - previous[0], point[1] - previous[1]))
        previous = point
    total = distances[-1]
    if total == 0:
        raise ValueError("the polyline has zero length. Supply at least two distinct points")
    return tuple(distance / total for distance in distances)


def _interval(start: int, end: int | None) -> None:
    # The last key + 1 must fit Nothing's unsigned 32-bit frame count.
    limit = 2**32 - 2
    if type(start) is not int:
        raise TypeError("start must be an integer frame")
    if end is not None and type(end) is not int:
        raise TypeError("end must be an integer frame")
    if not 0 <= start <= limit:
        raise ValueError(f"start frame must be in [0, {limit}]")
    if end is not None and not start < end <= limit:
        raise ValueError(f"exclusive end frame must be after {start} and at most {limit}")


def during(
    parent: _Container, *, start: int = 0, end: int | None = None, at: _Point = (0, 0)
) -> _Group:
    """Add and return a group visible on scene frames [start, end).

    Omit end to keep it visible. Children stay on the scene clock.
    Use a child for a separate fade.
    For a separately editable window, create the group directly and keep
    the track returned by group.opacity.hold before sharing the group.
    """
    _interval(start, end)
    if start == 0 and end is None:
        return parent.group(at=at)
    if not parent._timed:
        raise ValueError("timed visibility requires a scene fps")
    group = parent.group(at=at, opacity=0)
    keys = [(start, 1), (end, 0)] if end is not None else [(0, 0), (start, 1)]
    group.opacity.hold(keys, fill="freeze")
    return group


class Word(NamedTuple):
    """A literal word on scene frames [start, end). Give each use a stable ID.

    id — Unique transcript identifier used to place page breaks.
    text — Literal copy, including its punctuation.
    start — First scene frame of this word.
    end — Exclusive scene frame at which this word finishes.
    """

    id: str
    text: str
    start: int
    end: int


def _break_ids(values: Sequence[str]) -> tuple[str, ...]:
    if not isinstance(values, Sequence) or isinstance(values, _ROW_EXCLUSIONS):
        raise TypeError("break_before must be a reusable ordered sequence of word IDs. "
                        "Save a finite ordered stream as a tuple before the first attempt")
    keys = _snapshot("break_before", values)
    seen = set()
    for i, key in enumerate(keys):
        if not isinstance(key, str):
            raise TypeError(f"break_before[{i}] must be a string word ID")
        if not key.strip() or key in seen:
            raise ValueError(f"break_before[{i}] is a blank or repeated word ID {key!r}")
        seen.add(key)
    return keys


def pages(
    words: Iterable[Word], *, break_before: Sequence[str] = ()
) -> tuple[tuple[Word, ...], ...]:
    """Return a tuple of pages, each a tuple of the supplied Word objects.

    Supply break_before as a reusable sequence of distinct nonblank string
    IDs, such as a list or tuple. Each ID starts a page in transcript order
    and must follow the first word. Save a finite stream of IDs as a tuple
    before the first attempt.

    After copying and checking the IDs, pages reads the entire ordered word
    stream before checking for overlap and locating breaks. Save the words
    first for retries. You choose how long pages stay visible during pauses.
    """
    breaks = _break_ids(break_before)
    if isinstance(words, _ROW_EXCLUSIONS):
        raise TypeError("words must be an ordered iterable of Word objects")
    items = tuple(words)
    if not items:
        raise ValueError("empty transcript")
    positions = {}
    for i, word in enumerate(items):
        if not isinstance(word, Word):
            raise TypeError(f"expected a Word at index {i}")
        if not isinstance(word.id, str) or not word.id.strip() or word.id in positions:
            raise ValueError(f"missing or duplicate word ID at index {i}")
        if not isinstance(word.text, str) or not word.text.strip():
            raise ValueError(f"missing text for {word.id}")
        if word.end is None:
            raise ValueError(f"missing end for {word.id}")
        with _item(f"words[{i}] ({word.id})"):
            _interval(word.start, word.end)
        if i and word.start < items[i - 1].end:
            raise ValueError(f"overlap or out-of-order word at {word.id}")
        positions[word.id] = i
    cuts = [0]
    for i, key in enumerate(breaks):
        if key not in positions:
            raise ValueError(f"break_before[{i}] names missing word ID {key!r}")
        if positions[key] <= cuts[-1]:
            raise ValueError(f"break_before[{i}] is first or out of order at {key!r}")
        cuts.append(positions[key])
    cuts.append(len(items))
    return tuple(items[a:b] for a, b in pairwise(cuts))


def cue(
    line: _Text, text: str, *, start: int, end: int | None = None, active: str, idle: str
) -> _Span:
    """Append and return a literal span colored active on scene frames [start, end).

    The fill is idle otherwise. Omit end to keep the active fill. Supply
    separators yourself. For a separately editable highlight on a known
    timed line, append a span directly and keep the track returned by
    span.fill.hold before sharing the span.
    """
    _interval(start, end)
    # Reject invalid tracks before appending any text to the caller's line.
    _color(active)
    _color(idle)
    if start == 0 and end is None:
        return line.span(text, fill=active)
    if not line._timed:
        raise ValueError("timed words require a scene fps")
    keys = [(start, active), (end, idle)] if end is not None else [(0, idle), (start, active)]
    span = line.span(text, fill=idle)
    span.fill.hold(keys, fill="freeze")
    return span
