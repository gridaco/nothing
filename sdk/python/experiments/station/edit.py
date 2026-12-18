"""Station recipe for adjacent, same-rate V1 drawings in a new film folder."""

import re
from collections.abc import Mapping
from fractions import Fraction
from typing import NamedTuple
from xml.etree import ElementTree

import nothing as n

_MAX = 2**32 - 1


class _Placement(NamedTuple):
    drawing: n.Drawing
    begin: int
    end: int
    in_point: int


def sequence(*, fps: int | Fraction) -> "_Sequence":
    """Start a cut on an exact clock. The first drawing sets the canvas size."""
    if type(fps) not in (int, Fraction):
        raise TypeError("fps must be an integer or Fraction")
    if not 0 < fps <= 240 or max(fps.numerator, fps.denominator) > _MAX:
        raise ValueError(
            "expected a positive timeline rate up to 240 with 32-bit terms"
        )
    return _Sequence(Fraction(fps))


class _Sequence:
    def __init__(self, fps: Fraction):
        self._fps = fps
        self._size: tuple[int, int] | None = None
        self._rows: list[_Placement] = []

    def append(self, drawing: n.Drawing, *, frames: int, start: int = 0) -> None:
        """Append a frozen drawing. Both length and in-point count ticks of the cut."""
        if not isinstance(drawing, n.Drawing):
            raise TypeError("freeze the drawing before adding it to a cut")
        if type(frames) is not int or type(start) is not int:
            raise TypeError("frames and start must be integers")
        left = self._rows[-1].end if self._rows else 0
        if frames <= 0 or start < 0 or max(left, start) + frames > _MAX:
            raise ValueError("expected nonempty 32-bit project and source intervals")

        root = ElementTree.fromstring(drawing.ncf())
        size = (int(root.attrib["width"]), int(root.attrib["height"]))
        if max(size) > 8192 or (self._size is not None and size != self._size):
            raise ValueError("use matching canvases up to 8192 pixels on each axis")
        rate = root.get("frame-rate")
        if rate is not None and Fraction(rate) != self._fps:
            raise ValueError("this recipe uses one frame rate for all timed drawings")

        self._size = size
        self._rows.append(_Placement(drawing, left, left + frames, start))

    def files(self, names: Mapping[n.Drawing, str]) -> dict[str, bytes]:
        """Return a fresh timeline and one named NCF per distinct drawing value."""
        if self._size is None:
            raise ValueError("append a drawing before exporting the cut")
        if not isinstance(names, Mapping):
            raise TypeError("expected a mapping of drawings to .nothing paths")
        names = dict(names)
        if names.keys() != {row.drawing for row in self._rows}:
            raise ValueError("name exactly the drawings in this cut")

        width, height = self._size
        rate = f"{self._fps.numerator}/{self._fps.denominator}"
        lines = ["#timeline 0.9", f"composition fps {rate} size {width}x{height}"]
        result = {}
        paths = set()
        for drawing, name in names.items():
            # A small filename subset keeps every target inside the new folder.
            if not isinstance(name, str) or not re.fullmatch(
                r"(?:[\w-]+/)*[\w-][\w #-]*\.nothing", name
            ):
                raise ValueError(f"expected a local .nothing path, got {name!r}")
            if name.casefold() in paths:
                raise ValueError(f"two drawings share the path {name!r}")
            paths.add(name.casefold())
            result[name] = drawing.ncf()

        for drawing, left, right, start in self._rows:
            name = names[drawing]
            target = f'"{name}"' if " " in name or "#" in name else name
            offset = f" in {start}" if start else ""
            lines.append(f"[{left},{right}) V1 {target}{offset}")
        result["composition.timeline"] = ("\n".join(lines) + "\n").encode()
        return result
