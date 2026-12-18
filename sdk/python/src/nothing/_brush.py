"""Stroke artwork. A single type track may switch how a trim reveals it."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from functools import partial
from pathlib import PureWindowsPath
from typing import get_args
from xml.etree import ElementTree as ET

from ._batches import _batch
from ._choices import BrushKind as _Mode, BrushOverlap as _Overlap
from ._properties import (
    _Clock, _HeldProperty, _Orient, _Point, _Keyable, _choice, _integer, _line, _number,
    _orient, _positive_number, _unit,
)

_Profile = Sequence[float]
_Slice = float | tuple[float] | _Point

_spacing = partial(_positive_number, "spacing")
_phase = partial(_number, "phase")
_overlap = partial(_choice, "overlap", options=get_args(_Overlap))
_seed = partial(_integer, "seed")
_size_variation = partial(_unit, "size variation")
_angle_variation = partial(_number, "angle variation", length=True)


def _href(value: str) -> str:
    """Keep relative asset paths verbatim. Only a reader opens the artwork."""
    path = _line("href", value)
    if not path.strip() or PureWindowsPath(path).anchor or ":" in path.split("/")[0]:
        raise ValueError("href must be a relative file path")
    return path


def _slice(value: _Slice) -> str:
    values = (value,) if isinstance(value, (int, float)) else _batch("slice", value, form="lengths")
    if not 1 <= len(values) <= 2:
        raise ValueError("slice needs one or two lengths")
    return " ".join(_number(f"slice[{i}]", v, length=True) for i, v in enumerate(values))


def _positions(positions: tuple[float, ...]) -> str:
    if not positions:
        raise ValueError("profile positions need at least one position")
    encoded = []
    for i, value in enumerate(positions):
        encoded.append(_unit(f"positions[{i}]", value))
        if i and value < positions[i - 1]:
            raise ValueError(f"positions[{i}] must be at least positions[{i - 1}]")
    return " ".join(encoded)


def _has_track(node: ET.Element, name: str) -> bool:
    return node.find(f"animate[@attributeName='{name}']") is not None


@dataclass(frozen=True, eq=False)
class Brush:
    """Edit a brush and its stroke's width profile on the same clock as the trim."""

    # Explicit slots keep the frozen setter bound to this class on Python 3.11–3.13.
    __slots__ = ("_stroke", "_node", "_timed")

    _stroke: ET.Element
    _node: ET.Element
    _timed: _Clock

    def __reduce__(self) -> tuple[type[Brush], tuple[ET.Element, ET.Element, _Clock]]:
        # Reconstruct copies through the frozen initializer instead of assigning slots.
        return type(self), (self._stroke, self._node, self._timed)

    def _mode(self, mode: _Mode) -> str:
        _choice("brush type", mode, get_args(_Mode))
        if mode == "scatter":
            # A spacing track can override the base distance but cannot replace it.
            if "spacing" not in self._node.attrib:
                raise ValueError("a scatter brush on a stroke needs positive spacing at creation")
            if "stroke-profile-widths" in self._stroke.attrib:
                raise ValueError("a stroke with a width profile cannot use scatter")
        if mode == "stretch-progressive":
            trim = self._stroke.find("trim")
            if trim is not None and not len(trim):
                start, end = float(trim.attrib["start"]), float(trim.attrib["end"])
                if end > start and (start < 0 or end > 1):
                    raise ValueError("stretch-progressive needs a trim within one authored lap")
        return mode

    @property
    def type(self) -> _HeldProperty[_Mode]:
        """Hold a fitting mode. Switching to scatter requires spacing at creation."""
        return _HeldProperty(self._node, self._timed, "type", self._mode)

    @property
    def spacing(self) -> _Keyable[float]:
        """Scatter distance between centers in local contour units.

        To change the base, rerun the drawing with a new spacing= argument.
        To animate it, try brush.spacing.hold([(0, 60), (12, 30)], fill="freeze").
        """
        return _Keyable(self._node, self._timed, "spacing", _spacing)

    @property
    def phase(self) -> _Keyable[float]:
        """Shift copies along the contour by a signed distance in local units."""
        return _Keyable(self._node, self._timed, "phase", _phase)

    @property
    def orient(self) -> _HeldProperty[_Orient]:
        """Hold "auto" to follow the tangent or "none" to keep copies upright."""
        return _HeldProperty(self._node, self._timed, "orient", _orient)

    @property
    def overlap(self) -> _HeldProperty[_Overlap]:
        """Where copies overlap, accumulate coverage or keep the maximum."""
        return _HeldProperty(self._node, self._timed, "overlap", _overlap)

    @property
    def seed(self) -> _HeldProperty[int]:
        """Unsigned 32-bit seed for repeatable size and angle variation."""
        return _HeldProperty(self._node, self._timed, "seed", _seed)

    @property
    def size_variation(self) -> _Keyable[float]:
        """Maximum relative size change per copy, from 0 to 1 in either direction."""
        return _Keyable(self._node, self._timed, "size-variation", _size_variation)

    @property
    def angle_variation(self) -> _Keyable[float]:
        """Maximum turn either way from each copy's orientation, in degrees."""
        return _Keyable(self._node, self._timed, "angle-variation", _angle_variation)

    @property
    def slice(self) -> _HeldProperty[_Slice]:
        """Hold one length, or a list or tuple of one or two lengths."""
        return _HeldProperty(self._node, self._timed, "slice", _slice)

    def _widths(self, widths: tuple[float, ...]) -> str:
        if self._node.get("type") == "scatter" and not _has_track(self._node, "type"):
            raise ValueError("profile widths require a stretch or stretch-progressive brush")
        if not widths:
            raise ValueError("profile widths need at least one width multiplier")
        return " ".join(_number(f"widths[{i}]", v, length=True) for i, v in enumerate(widths))

    def _encode_widths(self, values: _Profile) -> str:
        return self._widths(_batch("widths", values, form="width multipliers"))

    def _encode_positions(self, values: _Profile) -> str:
        name = "stroke-profile-widths"
        if name not in self._stroke.attrib and not _has_track(self._stroke, name):
            raise ValueError("profile positions require profile widths")
        return _positions(_batch("positions", values, form="positions in [0, 1]"))

    @property
    def widths(self) -> _HeldProperty[_Profile]:
        """Hold a nonempty list or tuple of nonnegative width multipliers."""
        return _HeldProperty(
            self._stroke, self._timed, "stroke-profile-widths", self._encode_widths
        )

    @property
    def positions(self) -> _HeldProperty[_Profile]:
        """Hold a nonempty list or tuple of nondecreasing positions in [0, 1]."""
        return _HeldProperty(
            self._stroke, self._timed, "stroke-profile-positions", self._encode_positions
        )


@dataclass(frozen=True, slots=True, eq=False)
class _Brushable:
    _stroke: ET.Element
    _timed: _Clock
    _closed: bool

    def brush(
        self,
        href: str,
        *,
        type: _Mode = "stretch",
        spacing: float | None = None,
        phase: float | None = None,
        orient: _Orient | None = None,
        overlap: _Overlap | None = None,
        seed: int | None = None,
        size_variation: float | None = None,
        angle_variation: float | None = None,
        slice: _Slice | None = None,
        widths: _Profile | None = None,
        positions: _Profile | None = None,
    ) -> Brush:
        """Fit SVG ink or PNG alpha. Scatter needs spacing, stretch allows a width profile.

        Stretch refits the visible trim. Stretch-progressive reveals the finished
        mark. Supply spacing up front to switch into scatter on a held type key.
        Change the base distance between centers in local contour units by
        rerunning with a new spacing=. Animate with brush.spacing.linear or hold.

        Pass widths as a nonempty list or tuple of nonnegative multipliers.
        Optional positions take a list or tuple with one nondecreasing value
        in [0, 1] per width. For slice use one length or a list or tuple of
        one or two lengths.
        """
        stroke = self._stroke
        if stroke.find("brush") is not None:
            raise ValueError("a stroke can have only one brush")
        if stroke.find("trim") is None:
            raise ValueError("text and boolean strokes cannot take a brush")
        if stroke.get("stroke-align", "center") != "center" or any(
            key.get("value") != "center"
            for key in stroke.iterfind("animate[@attributeName='stroke-align']/key")
        ):
            raise ValueError("a brushed stroke requires center alignment")

        # Validate both owners before attaching the brush or writing the profile.
        node = ET.Element("brush", href=_href(href))
        brush = Brush(stroke, node, self._timed)
        if spacing is not None:
            node.set("spacing", _spacing(spacing))
        node.set("type", brush._mode(type))
        if phase is not None:
            node.set("phase", _phase(phase))
        if orient is not None:
            node.set("orient", _orient(orient))
        if overlap is not None:
            node.set("overlap", _overlap(overlap))
        if seed is not None:
            node.set("seed", _seed(seed))
        if size_variation is not None:
            node.set("size-variation", _size_variation(size_variation))
        if angle_variation is not None:
            node.set("angle-variation", _angle_variation(angle_variation))
        if type == "scatter" and (size_variation or angle_variation):
            if phase is not None and spacing is not None and abs(phase / spacing) >= 2**51:
                raise ValueError("scatter phase is too large for variation at this spacing")
        if slice is not None:
            node.set("slice", _slice(slice))
        profile = {}
        if widths is not None:
            widths = _batch("widths", widths, form="width multipliers")
            profile["stroke-profile-widths"] = brush._widths(widths)
        if positions is not None:
            positions = _batch("positions", positions, form="positions in [0, 1]")
            profile["stroke-profile-positions"] = _positions(positions)
            if widths is None or len(positions) != len(widths):
                raise ValueError("profile positions require one value for each width")
        stroke.attrib.update(profile)
        stroke.append(node)
        return brush
