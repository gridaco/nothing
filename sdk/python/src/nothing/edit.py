"""Experimental picture editing with frozen drawings and one shared frame rate.

Use controls to discover what a copy can change. Use Shot to declare
available frames. Composition.place returns an independent
placement with transform and opacity tracks in composition frames. Use
Composition.masked for a moving path or Composition.matte for a shared shot.
A centered dissolve borrows frames on both sides of a cut. Composition.files
returns main.nothing and its editable sources. The caller owns the timeline and I/O.
"""

from __future__ import annotations

import re
from copy import deepcopy
from dataclasses import dataclass, field
from fractions import Fraction
from typing import Generic, Literal, TypeVar, get_args, overload
from xml.etree import ElementTree as ET

from ._attachment import _Context
from ._choices import MaskKind
from ._controls import _declarations, controls
from ._frames import _OMITTED, _check_frames, _crop_frames
from ._path import _path
from ._properties import _Clock, _Point, _Property, _U32_MAX, _choice, _color, _integer, _opacity, _source_time
from .animation import _Address, _Seconds
from ._scene import Drawing, Scene, _serialize
from ._sequences import _Picture
from ._transform import _SequenceBlend, _Transform, _transform_attrs
from .paint import _fill

__all__ = ["Shot", "Composition", "controls"]


@dataclass(frozen=True, slots=True)
class Shot:
    """One timed Drawing named by a lowercase file stem, usable on [0, frames).

    The author declares the available span independently of the last key.
    Reuse the same Shot to share a file across placements.

    name — Lowercase file stem without an extension.
    drawing — Frozen artwork shared by every use of this shot.
    frames — Positive number of available source frames.
    """

    name: str
    drawing: Drawing
    frames: int = field(kw_only=True)
    _fps: Fraction = field(init=False, repr=False)
    _size: tuple[float, float] | None = field(init=False, repr=False)
    _opaque: bool = field(init=False, repr=False)
    _actions: frozenset[str] = field(init=False, repr=False)
    _parameters: frozenset[str] = field(init=False, repr=False)

    def __post_init__(self) -> None:
        if type(self.name) is not str:
            raise TypeError("shot name must be a string")
        if not re.fullmatch(r"[a-z0-9][a-z0-9_-]{0,246}", self.name):
            raise ValueError("use a lowercase ASCII shot name without a path or extension")
        if re.fullmatch(r"main|con|prn|aux|nul|(?:com|lpt)[1-9]", self.name):
            raise ValueError(f"reserved shot name {self.name!r}")
        if type(self.drawing) is not Drawing:
            raise TypeError("a shot requires a frozen Drawing")
        _integer("frames", self.frames, 1)
        scene = ET.fromstring(self.drawing.ncf())
        inputs = _declarations(scene)
        if inputs.fps is None:
            raise ValueError("supply fps on the shot's Scene")
        size = None
        if "width" in scene.attrib:
            size = float(scene.attrib["width"]), float(scene.attrib["height"])
        opaque = scene.get("background", "").lower().endswith("ff") and all(
            key.attrib["value"].lower().endswith("ff")
            for key in scene.iterfind("animate[@attributeName='background']/key")
        )
        object.__setattr__(self, "_fps", inputs.fps)
        object.__setattr__(self, "_size", size)
        object.__setattr__(self, "_opaque", opaque)
        object.__setattr__(self, "_actions", frozenset(inputs.actions))
        object.__setattr__(self, "_parameters", frozenset(inputs.parameters))

    def _check_window(self, start: int, duration: int, source_start: int) -> None:
        _check_frames(f"shot {self.name!r}", start, duration, source_start)
        if source_start + duration > self.frames:
            raise ValueError(f"shot {self.name!r} source window [{source_start}, "
                             f"{source_start + duration}) exceeds {self.frames} frames")


@dataclass(slots=True, eq=False)
class _Placement(_Picture):
    _shot: Shot
    _start: int
    _duration: int
    _source_start: int
    _root: ET.Element
    _timed: _Clock
    _context: _Context
    _head: int = 0
    _tail: int = 0

    def _source_clock(self, name: str, *, action: bool) -> Fraction:
        kind = "action" if action else "parameter"
        if type(name) is not str:
            raise TypeError(f"supply the {kind} name from the frozen shot")
        names = self._shot._actions if action else self._shot._parameters
        if name not in names:
            message = f"shot {self._shot.name!r} has no {kind} {name!r}"
            if not names:
                raise ValueError(f"{message}. This shot exposes no {kind}s.")
            # Show only complete, usable names, even on a large rig.
            shown = sorted(n for n in names if len(n) <= 64)[:6]
            if not shown:
                raise ValueError(f"{message}. Available {kind} names are too long to list.")
            message += f". Available {kind}s include {', '.join(map(repr, shown))}"
            if len(shown) < len(names):
                message += f" and {len(names) - len(shown)} more"
            raise ValueError(message + ".")
        return self._shot._fps

    @property
    def _identity(self) -> bool:
        attrs = self._root.attrib
        return (
            attrs.get("blend-mode", "normal") == "normal"
            and not {"u", "v", "vertex", "along", "orient"}.intersection(attrs)
            and float(attrs.get("gain", "1")) == 1
            and float(attrs.get("order", "0")) == 0
            and all(float(attrs[name]) == 1 for name in ("scale-x", "scale-y", "opacity"))
            and all(float(attrs.get(name, "0")) == 0 for name in (
                "translate-x", "translate-y", "rotate", "skew-x", "pivot-x", "pivot-y",
            ))
        )

    def _check_effect(self) -> None:
        # Check at write time, even for handles acquired before the dissolve.
        if self._head or self._tail:
            if self._head and self._tail:
                locked = "both left and right dissolves"
            else:
                locked = "the left dissolve" if self._head else "the right dissolve"
            raise ValueError(f"shot {self._shot.name!r} is locked by {locked}. "
                             "Remove each on the owning stack with dissolve(..., frames=0)")

    def _encode_transform(self, name: str, value: float) -> str:
        self._check_effect()
        return _Transform._encode_transform(self, name, value)

    def _window(self) -> tuple[int, int, int]:
        return (self._start - self._head, self._duration + self._head + self._tail,
                self._source_start - self._head)

    def source_time(self, at: _Address) -> _Seconds:
        """Map a composition frame or seconds(...) to exact source seconds.

        The active window includes dissolve handles. A time outside it,
        including the exclusive end, raises ValueError.
        """
        return _source_time(at, self._shot._fps, *self._window())

    def _check_timing(self, **fields: int) -> None:
        # A lock takes precedence over range repairs, but callers still need type errors.
        if self._head or self._tail:
            supplied = {key: value for key, value in fields.items() if value is not _OMITTED}
            for key, value in supplied.items():
                if type(value) is not int:
                    raise TypeError(f"shot {self._shot.name!r} {key} in frames must be an integer")
            if supplied:
                self._check_effect()

    def replace_window(self, *, start: int, duration: int, source_start: int) -> None:
        """Replace the whole selection in integer frames.

        Set the composition start, positive duration and shot in-point together.
        If source_start + duration exceeds the shot length, ValueError leaves
        the old selection intact. Retry on the same handle. Remove adjoining
        dissolves before editing.
        """
        self._check_timing(start=start, duration=duration, source_start=source_start)
        self._shot._check_window(start, duration, source_start)
        self._start, self._duration, self._source_start = start, duration, source_start

    @overload
    def crop(self, *, start: int, end: int = ...) -> None: ...

    @overload
    def crop(self, *, end: int) -> None: ...

    def crop(self, *, start: int = _OMITTED, end: int = _OMITTED) -> None:
        """Keep the same samples inside one or both absolute composition frame edges."""
        self._check_timing(start=start, end=end)
        first, stop = _crop_frames(f"shot {self._shot.name!r}", self._start,
                                   self._start + self._duration, start, end)
        self.replace_window(start=first, duration=stop - first,
                            source_start=self._source_start + (first - self._start))

    def move(self, *, start: int) -> None:
        """Move to an absolute composition frame, keeping the selected source frames."""
        self.replace_window(start=start, duration=self._duration, source_start=self._source_start)

    def slip(self, *, source_start: int) -> None:
        """Set the absolute shot in-point in integer frames, keeping the parent window.

        The selection must fit the shot. Remove adjoining dissolves first.
        A rejected edit preserves this placement and all other uses.
        """
        self.replace_window(start=self._start, duration=self._duration, source_start=source_start)

    def _element(self) -> ET.Element:
        node = deepcopy(self._root)
        start, duration, source_start = self._window()
        source = Fraction(source_start, self._shot._fps)
        node.set("begin", f"{start}f")
        node.set("dur", f"{duration}f")
        node.set("source-start", f"{source}s")
        if self._head:
            # Keep the outgoing picture at full coverage under this ramp.
            opacity = _Property(node, self._timed, "opacity", _opacity)
            opacity.linear([(start, 0), (self._start + self._head, 1)], fill="freeze")
        return node


class _Layers:
    """One paint order and its cuts. All layers share the film's clock and filenames."""

    def __init__(
        self, size: tuple[int, int], fps: int | Fraction, shots: dict[str, Shot],
        canvas: ET.Element,
    ):
        self._size = size
        self._fps = fps
        self._shots = shots
        self._canvas = canvas
        self._layers: list[_Placement | _Masked[_Placement] | _Masked[_PathMask]] = []

    def place(
        self,
        shot: Shot,
        *,
        start: int,
        duration: int,
        source_start: int = 0,
        at: _Point = (0, 0),
        scale: _Point = (1, 1),
        rotation: float = 0,
        opacity: float = 1,
        pivot: _Point | None = None,
        skew_x: float | None = None,
        blend_mode: _SequenceBlend | None = None,
        gain: float | None = None,
        order: float | None = None,
    ) -> _Placement:
        """Place duration frames at start, beginning at source_start in the shot.

        The origin is the source's top left. Animate x, y, scale_x, scale_y,
        rotation, opacity, gain and order on the parent clock.
        """
        clip = self._placement(
            shot, start, duration, source_start, at, scale, rotation, opacity,
            pivot, skew_x, blend_mode, gain, order,
        )
        self._layers.append(clip)
        return clip

    def _placement(
        self, shot: Shot, start: int, duration: int, source_start: int,
        at: _Point, scale: _Point, rotation: float, opacity: float,
        pivot: _Point | None, skew_x: float | None, blend_mode: _SequenceBlend | None,
        gain: float | None, order: float | None, *, matte: bool = False,
    ) -> _Placement:
        """Register one validated reference, whether it paints or supplies coverage."""
        if type(shot) is not Shot:
            raise TypeError("a placement requires a Shot")
        if shot._fps != self._fps:
            raise ValueError(f"{shot.name} fps {shot._fps} must match {self._fps}")
        if self._shots.get(shot.name, shot) is not shot:
            raise ValueError(f"duplicate shot name {shot.name!r}, reuse the same Shot")
        shot._check_window(start, duration, source_start)
        attrs = _transform_attrs(at, scale, rotation, opacity)
        node = ET.Element("sequence", attrs, href=f"./{shot.name}.nothing")
        context = _Context(self._canvas, self._canvas, in_mask=matte)
        clip = _Placement(shot, start, duration, source_start, node, self._fps, context)
        clip._set_gain(gain)
        clip.transform(pivot=pivot, skew_x=skew_x, blend_mode=blend_mode, order=order)
        # All placement masks share one document ID space, even in another stack.
        self._canvas.append(node)
        self._shots[shot.name] = shot
        return clip

    def dissolve(self, outgoing: _Placement, incoming: _Placement, *, frames: int) -> None:
        """Set an even, centered dissolve at a cut. Use zero to restore the cut.

        The placements must be consecutive in paint order and meet in time.
        Both need opaque scene backgrounds, matching canvases and untouched
        placement properties. A dissolve of N frames needs N/2 usable source
        frames after the outgoing window and N/2 before the incoming window.
        The cut frame and total length stay fixed. If this raises ValueError,
        the previous edit stays intact.
        """
        _integer("frames", frames)
        if frames % 2:
            raise ValueError("a centered dissolve requires an even frame count")
        if type(outgoing) is not _Placement or type(incoming) is not _Placement:
            raise TypeError("supply two placement handles")
        if outgoing not in self._layers or incoming not in self._layers:
            raise ValueError("both placements must belong to this same layer stack")
        if self._layers.index(outgoing) + 1 != self._layers.index(incoming):
            raise ValueError("placements must be consecutive in paint order")
        if outgoing._start + outgoing._duration != incoming._start:
            raise ValueError("placements must meet at a cut")
        half = frames // 2
        for clip in (outgoing, incoming):
            # An unsized source uses this composition's viewport at each placement.
            if clip._shot._size not in (None, self._size) or not clip._shot._opaque:
                raise ValueError(f"{clip._shot.name} needs a matching canvas and opaque background")
            if not clip._identity or any(child.tag != "performance" for child in clip._root):
                raise ValueError("a dissolve requires unmodified placement properties")
        if (outgoing._head + half > outgoing._duration
                or incoming._tail + half > incoming._duration):
            raise ValueError("dissolve must fit both placements without crossing another dissolve")
        if incoming._start + half >= _U32_MAX:
            raise ValueError("last dissolve key exceeds the Nothing frame count")
        available = outgoing._shot.frames - outgoing._source_start - outgoing._duration
        for side, clip, count in (("outgoing", outgoing, available),
                                  ("incoming", incoming, incoming._source_start)):
            if count < half:
                short = half - count
                unit = "frame" if short == 1 else "frames"
                raise ValueError(f"{side} {clip._shot.name} short by {short} {unit}")
        outgoing._tail = incoming._head = half


@dataclass(frozen=True, slots=True, eq=False)
class _PathMask(_Transform):
    """Tracks move one closed path independently of the pictures it reveals."""

    _root: ET.Element
    _timed: _Clock

    def _encode_transform(self, name: str, value: float) -> str:
        if name == "opacity" and self._root.find("fill") is None:
            raise ValueError("opacity requires an alpha or luminance mask")
        return _Transform._encode_transform(self, name, value)


_Mask = TypeVar("_Mask", _PathMask, _Placement)


class _Masked(_Layers, Generic[_Mask]):
    """Place and dissolve shots under one mask, in composition frames."""

    def __init__(self, parent: Composition, mask: _Mask, mode: str):
        super().__init__(parent._size, parent._fps, parent._shots, parent._canvas)
        self._mask: _Mask = mask
        self._mode = mode

    @property
    def mask(self) -> _Mask:
        """Editable opening from masked() or the independent matte placement from matte()."""
        return self._mask

    def _element(self) -> ET.Element:
        group = ET.Element("group", {"blend-mode": "normal"})
        source = ET.SubElement(group, "mask", type=self._mode)
        if isinstance(self._mask, _Placement):
            # NCF takes a shape here. Its unpainted geometry hosts the referenced
            # shot at the origin. Only the sequence contributes coverage.
            shape = ET.SubElement(source, "shape")
            width, height = self._size
            ET.SubElement(shape, "rect", {
                "width": str(width), "height": str(height), "anchor-u": "0", "anchor-v": "0",
            })
            shape.append(self._mask._element())
        else:
            source.append(deepcopy(self._mask._root))
        group.extend(layer._element() for layer in self._layers)
        return group


class Composition(_Layers):
    """Layer shots on a transparent canvas in call order by default.

    Animate a placement's order to sort the parent. Rig syntax inside a
    linked shot affects only that shot.
    """

    def __init__(self, width: int, height: int, *, fps: int | Fraction):
        if fps is None:
            raise TypeError("a composition requires fps")
        _integer("width", width, 1)
        _integer("height", height, 1)
        super().__init__((width, height), fps, {}, Scene(width, height, fps=fps)._root)

    def masked(
        self,
        path: str,
        *,
        at: _Point = (0, 0),
        scale: _Point = (1, 1),
        rotation: float = 0,
        mode: MaskKind = "geometry",
        fill: str | None = None,
    ) -> _Masked[_PathMask]:
        """Add an isolated group here in paint order. Close each drawn subpath.

        Place shots with group.place and move the opening with group.mask.x,
        y, scale_x, scale_y or rotation. Both use film coordinates and frames.
        Geometry uses the interior. Alpha and luminance require a solid fill
        and also support group.mask.opacity. Coverage applies once to the group.
        """
        _choice("mask mode", mode, get_args(MaskKind))
        _, closed = _path(path)
        if not closed:
            raise ValueError("close the mask path with Z")
        shape = ET.Element("shape", _transform_attrs(at, scale, rotation, 1))
        ET.SubElement(shape, "path", d=path)
        if mode == "geometry":
            if fill is not None:
                raise ValueError("a geometry mask takes no fill")
        else:
            if fill is None:
                raise ValueError(f"mask mode {mode} requires a fill")
            _fill(shape, _color(fill))
        group = _Masked(self, _PathMask(shape, self._fps), mode)
        self._layers.append(group)
        return group

    def matte(
        self,
        shot: Shot,
        *,
        mode: Literal["alpha", "luminance"],
        start: int,
        duration: int,
        source_start: int = 0,
        at: _Point = (0, 0),
        scale: _Point = (1, 1),
        rotation: float = 0,
        opacity: float = 1,
        pivot: _Point | None = None,
        skew_x: float | None = None,
        blend_mode: _SequenceBlend | None = None,
    ) -> _Masked[_Placement]:
        """Reveal a group through another shot's alpha or luminance.

        The matte placement supplies coverage only during its own window.
        Use group.mask to animate that placement and group.place for content.
        Only place accepts gain and order at construction.
        Reuse one Shot to share the drawing with independent placement clocks.
        """
        if type(mode) is not str or mode not in ("alpha", "luminance"):
            raise ValueError("a matte shot requires alpha or luminance mode")
        mask = self._placement(
            shot, start, duration, source_start, at, scale, rotation, opacity,
            pivot, skew_x, blend_mode, None, None, matte=True,
        )
        group = _Masked(self, mask, mode)
        self._layers.append(group)
        return group

    def files(self) -> dict[str, bytes]:
        """Return a fresh snapshot of main.nothing and its sibling shot files.

        The caller supplies the optional composition.timeline separately.
        """
        # Rebuild the layers in paint order with their current trims and dissolves.
        root = ET.Element("scene", self._canvas.attrib)
        root.extend(layer._element() for layer in self._layers)
        result = {"main.nothing": _serialize(root)}
        for name, shot in self._shots.items():
            result[f"{name}.nothing"] = shot.drawing.ncf()
        return result
