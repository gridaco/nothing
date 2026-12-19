"""Experimental lettering. Measure once with Nothing, then place groups in Python."""

import json
import subprocess
import warnings
from dataclasses import dataclass
from itertools import groupby
from math import isclose
from os import PathLike
from pathlib import Path
from typing import Literal, NamedTuple

from ._batches import _pair_values
from ._geometry import _Container, _Contour, _Follower, _Group
from ._native import _cli
from ._properties import (
    _Point, _color, _integer, _line, _number, _pair, _progress, _size,
)

__all__ = ["measure"]

_Unit = Literal["cluster", "word"]


class _Cluster(NamedTuple):
    text: str
    x: float
    advance: float


class _Placed(NamedTuple):
    """One piece of a measured line placed on a baseline.

    text — Literal cluster or word in this piece.
    group — Live group to animate independently of the other pieces.
    x — Original horizontal position of the group in parent units.
    y — Original baseline position of the group in parent units.
    """

    text: str
    group: _Group
    x: float
    y: float


class _Attached(NamedTuple):
    """One piece of a measured line following a contour.

    text — Literal cluster or word in this piece.
    group — Live group attached to the contour and oriented along its tangent.
    along — Original position as a fraction of contour length.
    """

    text: str
    group: _Follower
    along: float


class _Run(NamedTuple):
    clusters: tuple[_Cluster, ...]

    @property
    def center(self) -> float:
        first, last = self.clusters[0], self.clusters[-1]
        return (first.x + last.x + last.advance) / 2


@dataclass(frozen=True, slots=True)
class _Line:
    """A snapshot of one shaped line, including the advance of every space.

    advance — Total horizontal advance in scene units, including whitespace.
    """

    advance: float
    _clusters: tuple[_Cluster, ...]
    _font: str
    _size: float
    _weight: int

    def _runs(self, by: _Unit) -> tuple[_Run, ...]:
        if by == "cluster":
            return tuple(_Run((c,)) for c in self._clusters if not c.text.isspace())
        if by == "word":
            chunks = groupby(self._clusters, key=lambda c: c.text.isspace())
            return tuple(_Run(tuple(chunk)) for space, chunk in chunks if not space)
        raise ValueError("by must be cluster or word")

    def _write(self, group: _Group, run: _Run, fill: str) -> str:
        # Only the measured clusters are known to reshape safely in isolation.
        for c in run.clusters:
            group.text(c.text, at=(c.x - run.center, 0), font=self._font,
                       size=self._size, weight=self._weight, fill=fill)
        return "".join(c.text for c in run.clusters)

    def draw(
        self,
        parent: _Container,
        *,
        at: _Point,
        fill: str,
        anchor: Literal["start", "middle", "end"] = "start",
        by: _Unit = "cluster",
    ) -> tuple[_Placed, ...]:
        """Add groups on a baseline. Each result holds text, group and rest x, y.

        Pass a scene, a group or the .content of an inline sequence.
        Drawing visible text in a group inside a warp raises ValueError
        before insertion. Spaces alone return an empty tuple.
        """
        if not isinstance(parent, _Container):
            raise TypeError("draw requires a scene, a group or the .content of an inline sequence")
        origin = _pair_values("at (x, y)", at)
        _pair(("x", "y"), origin)
        _color(fill)
        offsets = {"start": 0, "middle": self.advance / 2, "end": self.advance}
        if type(anchor) is not str or anchor not in offsets:
            raise ValueError("anchor must be start, middle or end")
        x, y = origin
        runs = self._runs(by)
        positions = [x + (run.center - offsets[anchor]) for run in runs]
        # A late pivot can overflow even when both inputs fit. Check before insertion.
        for position in positions:
            _number("x", position)
        if runs:
            parent._check_shape_parent()
        placed = []
        for run, position in zip(runs, positions):
            group = parent.group(at=(position, y))
            placed.append(_Placed(self._write(group, run, fill), group, position, y))
        return tuple(placed)

    def follow(
        self,
        contour: _Contour,
        *,
        fill: str,
        start: float = 0,
        end: float = 1,
        by: _Unit = "cluster",
    ) -> tuple[_Attached, ...]:
        """Map pivots onto a contour interval. Return text, group and rest along.

        Use a contour that accepts attach(), such as a circle or a polyline.
        Each group faces the tangent. The interval sets spacing at the
        original size. A line of spaces adds no followers.
        """
        if not isinstance(contour, _Contour):
            raise TypeError("follow requires a contour such as a circle or polyline")
        _progress("start", contour._closed, start)
        _progress("end", contour._closed, end)
        if end <= start:
            raise ValueError("end must be after start")
        _color(fill)
        runs = self._runs(by)
        positions = [start + (end - start) * (run.center / self.advance) for run in runs]
        for along in positions:
            _progress("along", contour._closed, along)
        attached = []
        for run, along in zip(runs, positions):
            group = contour.attach(along=along, orient="auto")
            attached.append(_Attached(self._write(group, run, fill), group, along))
        return tuple(attached)


def _read(data: bytes, source: bytes) -> tuple[float, tuple[_Cluster, ...]]:
    """Check the entire partition of UTF-8 bytes and scene units before use."""
    try:
        result = json.loads(data)
        total, entries = result["advance"], result["clusters"]
        _number("advance", total)
        if total <= 0 or not isinstance(entries, list):
            raise ValueError("expected a positive advance and cluster array")
        clusters = []
        offset, pen = 0, 0.0
        for item in entries:
            start, end = item["start"], item["end"]
            if (
                type(start) is not int or type(end) is not int
                or start != offset or not start < end <= len(source)
            ):
                raise ValueError("invalid cluster byte range")
            x, width = item["x"], item["advance"]
            _number("x", x)
            _number("cluster advance", width)
            # Adding back the difference of two f64 pen positions can round.
            if x >= total or x + width <= x or not isclose(x, pen, rel_tol=1e-15):
                raise ValueError("invalid cluster positions")
            clusters.append(_Cluster(source[start:end].decode(), x, width))
            offset, pen = end, x + width
        if offset != len(source) or not isclose(pen, total, rel_tol=1e-15):
            raise ValueError("incomplete text coverage or inconsistent advance")
        return total, tuple(clusters)
    except (KeyError, TypeError, ValueError) as error:
        raise RuntimeError(f"Invalid native measure-text output ({error})") from error


def measure(
    copy: str,
    *,
    font: str,
    size: float,
    weight: int = 400,
    entry: str | PathLike[str] | None = None,
    executable: str | PathLike[str] | None = None,
) -> _Line:
    """Measure one nonempty Latin line with Nothing before placing it.

    Pass the project folder, composition.timeline or standalone .nothing
    entry to use its font bindings. Omit entry for installed fonts. Remeasure
    after changing the copy, style or bindings. No project media is opened.

    Read line.advance including spaces. Use line.draw(scene, at=..., fill=...)
    or line.follow(contour, fill=...) to add independently movable clusters.
    Both accept by="word". Only measure starts a process. A native refusal or
    malformed reply raises RuntimeError. Missing executables raise FileNotFoundError.
    """
    if not _line("copy", copy) or "\t" in copy:
        raise ValueError("expected a nonempty line without tabs")
    if not _line("font", font).strip() or "\t" in font:
        raise ValueError("font must name a family without tabs")
    em = _size(size)
    face = _integer("weight", weight, 1)
    if weight > 1000:
        raise ValueError("weight must be in [1, 1000]")
    binary = _cli(executable)
    command = [binary, "measure-text", "--font-family", font,
               "--font-size", em, "--font-weight", face]
    if entry is not None:
        if entry == "":
            raise ValueError("entry must name a project folder or file")
        command.extend(["--entry", Path(entry).absolute()])
    source = copy.encode()
    result = subprocess.run(
        command, input=source, capture_output=True, check=False,
    )
    detail = result.stderr.decode(errors="replace").strip()
    if result.returncode:
        raise RuntimeError(f"{Path(binary).name} measure-text exited with status {result.returncode}\n{detail}")
    if detail:
        warnings.warn(detail, RuntimeWarning, stacklevel=2)
    total, clusters = _read(result.stdout, source)
    return _Line(total, clusters, font, size, weight)
