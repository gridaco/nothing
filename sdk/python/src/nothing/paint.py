"""Reusable fill and stroke paints. Edit each application through its own layers.

Paint — One color string or the value returned by a paint factory.
Fill — One Paint or a nonempty list or tuple of paints in bottom-to-top order.
"""

from __future__ import annotations

from array import array
from collections.abc import Sequence
from copy import deepcopy
from dataclasses import dataclass
from functools import partial
from pathlib import PurePosixPath
from typing import Literal, cast, get_args
from xml.etree import ElementTree as ET

from ._attachment import _geometry_of
from ._batches import _batch, _item
from ._brush import _Brushable, _href
from ._choices import (
    GradientCoordinates as _Units, GradientKind as _Kind, PaintBlend as _Blend,
    StrokeAlignment as _Align, StrokeCap as _Cap, StrokeJoin as _Join,
)
from ._properties import (
    _Clock, _HeldProperty, _Keyable, _Point, _Property, _choice, _color, _number, _pair,
    _positive_number, _progress, _unit,
)

__all__ = ["solid", "image", "linear", "radial", "sweep", "diamond", "gradient", "Paint", "Fill"]

_Fit = Literal["xMidYMid slice"]
_Stops = Sequence[tuple[float, str]]

_blend = partial(_choice, "paint blend mode", options=get_args(_Blend))
_fit = partial(_choice, "image fit", options=get_args(_Fit))
_units = partial(_choice, "gradient units", options=get_args(_Units))
_offset = partial(_unit, "stop offset")


@dataclass(frozen=True, slots=True, eq=False)
class _Paint:
    _template: ET.Element


Paint = str | _Paint
Fill = Paint | Sequence[Paint]


def _paint(value: ET.Element, blend_mode: _Blend) -> _Paint:
    node = ET.Element("paint")
    if _blend(blend_mode) != "normal":
        node.set("blend-mode", blend_mode)
    node.append(value)
    return _Paint(node)


def solid(color: str, *, blend_mode: _Blend = "normal") -> _Paint:
    """A solid color. A plain color string uses normal blending."""
    return _paint(ET.Element("solid", color=_color(color)), blend_mode)


def _image_href(href: str) -> str:
    path = _href(href)
    if ":" in path:
        raise ValueError("image href must be a local relative path")
    if PurePosixPath(path).suffix.lower() not in (".png", ".jpg", ".jpeg", ".webp", ".gif", ".svg"):
        raise ValueError("image href needs a PNG, JPEG, WebP, GIF or SVG suffix")
    return path


def image(href: str, *, fit: _Fit = "xMidYMid slice", blend_mode: _Blend = "normal") -> _Paint:
    """Cover the local bounds with a still image relative to the .nothing file."""
    path = _image_href(href)
    return _paint(ET.Element("image", href=path, preserveAspectRatio=_fit(fit)), blend_mode)


_COORDINATES = {
    "linear": ("x1", "y1", "x2", "y2"),
    "radial": ("cx", "cy", "r"),
    "sweep": ("cx", "cy"),
    "diamond": ("cx", "cy", "rx", "ry"),
}


def _kind(node: ET.Element, value: _Kind) -> str:
    _choice("gradient type", value, get_args(_Kind))
    missing = [name for name in _COORDINATES[value] if name not in node.attrib]
    if missing:
        raise ValueError(f"{value} gradient needs {', '.join(missing)}")
    if value == "linear":
        # Endpoints must still differ after the reader converts to binary32.
        xy = array("f", (float(node.attrib[name]) for name in _COORDINATES[value]))
        if xy[:2] == xy[2:]:
            raise ValueError("linear gradient endpoints must differ at single precision")
    return value


def gradient(
    kind: _Kind,
    stops: _Stops,
    *,
    start: _Point | None = None,
    end: _Point | None = None,
    center: _Point | None = None,
    r: float | None = None,
    radii: _Point | None = None,
    blend_mode: _Blend = "normal",
) -> _Paint:
    """Supply geometry for every type a held key will use. Stops keep their order.

    Pass a list or tuple of (offset, color) pairs. Each pair is a list or
    tuple with an offset in [0, 1] and a color string. An empty ramp is valid.
    """
    node = ET.Element("gradient", gradientUnits="userSpaceOnUse")
    if start is not None:
        node.attrib.update(_pair(("x1", "y1"), start))
    if end is not None:
        node.attrib.update(_pair(("x2", "y2"), end))
    if center is not None:
        node.attrib.update(_pair(("cx", "cy"), center))
    if r is not None:
        node.set("r", _positive_number("r", r))
    if radii is not None:
        axes = _batch("radii", radii, form="two positive radii")
        if len(axes) != 2:
            raise TypeError("radii must be an (rx, ry) pair")
        node.set("rx", _positive_number("radii[0] (rx)", axes[0]))
        node.set("ry", _positive_number("radii[1] (ry)", axes[1]))
    node.set("type", _kind(node, kind))
    for i, stop in enumerate(_batch("stops", stops, form="(offset, color) pairs")):
        pair = _batch(f"stops[{i}]", stop, form="an offset and a color")
        if len(pair) != 2:
            raise TypeError(f"stops[{i}] must be an (offset, color) pair")
        offset = _unit(f"stops[{i}].offset", cast(float, pair[0]))
        with _item(f"stops[{i}].color"):
            color = _color(cast(str, pair[1]))
        ET.SubElement(node, "stop", {"offset": offset, "stop-color": color})
    return _paint(node, blend_mode)


def linear(start: _Point, end: _Point, stops: _Stops, *, blend_mode: _Blend = "normal") -> _Paint:
    """Run a local ramp from start to end. Pass a list or tuple of (offset, color) pairs."""
    return gradient("linear", stops, start=start, end=end, blend_mode=blend_mode)


def radial(center: _Point, r: float, stops: _Stops, *, blend_mode: _Blend = "normal") -> _Paint:
    """Run a ramp out to radius r. Pass a list or tuple of (offset, color) pairs."""
    return gradient("radial", stops, center=center, r=r, blend_mode=blend_mode)


def sweep(center: _Point, stops: _Stops, *, blend_mode: _Blend = "normal") -> _Paint:
    """Turn clockwise from +x. Pass a list or tuple of (offset, color) pairs."""
    return gradient("sweep", stops, center=center, blend_mode=blend_mode)


def diamond(
    center: _Point, radii: _Point, stops: _Stops, *, blend_mode: _Blend = "normal"
) -> _Paint:
    """Use radii (rx, ry) and a list or tuple of (offset, color) pairs."""
    return gradient("diamond", stops, center=center, radii=radii, blend_mode=blend_mode)


@dataclass(frozen=True, slots=True, eq=False)
class Stop:
    """One gradient stop, addressed in authored order even when offsets cross.

    offset — Ramp position from 0 to 1.
    color — Color channel at this stop, including its alpha.
    """

    offset: _Property[float]
    color: _Keyable[str]


@dataclass(frozen=True, slots=True, eq=False)
class Layer:
    """One applied paint. Its geometry, stops and blend mode belong to this layer."""

    _node: ET.Element
    _timed: _Clock

    def _value(self, tag: str) -> ET.Element:
        value = self._node.find(tag)
        if value is None:
            raise ValueError(f"expected a {tag} paint, found {self._node[0].tag}")
        return value

    @property
    def blend_mode(self) -> _HeldProperty[_Blend]:
        """Hold the blend mode for this layer independently of the drawable."""
        return _HeldProperty(self._node, self._timed, "blend-mode", _blend)

    @property
    def color(self) -> _Keyable[str]:
        """Solid paint color. For a gradient, key the colors on its stops."""
        return _Keyable(self._value("solid"), self._timed, "color", _color)

    @property
    def fit(self) -> _HeldProperty[_Fit]:
        """Image fit. The supported value "xMidYMid slice" centers and covers the bounds."""
        return _HeldProperty(self._value("image"), self._timed, "preserveAspectRatio", _fit)

    @property
    def type(self) -> _HeldProperty[_Kind]:
        """Hold a gradient kind. Supply its coordinates when creating the gradient."""
        node = self._value("gradient")
        return _HeldProperty(node, self._timed, "type", partial(_kind, node))

    @property
    def units(self) -> _HeldProperty[_Units]:
        """Gradient coordinate space. The supported value is "userSpaceOnUse"."""
        return _HeldProperty(self._value("gradient"), self._timed, "gradientUnits", _units)

    @property
    def stops(self) -> tuple[Stop, ...]:
        """Gradient stop handles in authored order, even if their offsets cross."""
        return tuple(
            Stop(_Property(s, self._timed, "offset", _offset),
                 _Keyable(s, self._timed, "stop-color", _color))
            for s in self._value("gradient").iterfind("stop")
        )

    def _coordinate(self, name: str) -> _Property[float]:
        node = self._value("gradient")
        if name not in node.attrib:
            raise ValueError(f"supply {name} on the gradient before keying it")
        encoder = _positive_number if name in ("r", "rx", "ry") else _number
        return _Property(node, self._timed, name, partial(encoder, name))

    @property
    def x1(self) -> _Property[float]:
        """Local x of the gradient start. Supply start when creating the ramp."""
        return self._coordinate("x1")

    @property
    def y1(self) -> _Property[float]:
        """Local y of the gradient start. Supply start when creating the ramp."""
        return self._coordinate("y1")

    @property
    def x2(self) -> _Property[float]:
        """Local x of the gradient end. Supply end when creating the ramp."""
        return self._coordinate("x2")

    @property
    def y2(self) -> _Property[float]:
        """Local y of the gradient end. Supply end when creating the ramp."""
        return self._coordinate("y2")

    @property
    def cx(self) -> _Property[float]:
        """Local x of the gradient center. Supply center when creating the ramp."""
        return self._coordinate("cx")

    @property
    def cy(self) -> _Property[float]:
        """Local y of the gradient center. Supply center when creating the ramp."""
        return self._coordinate("cy")

    @property
    def r(self) -> _Property[float]:
        """Positive radial gradient radius in local units."""
        return self._coordinate("r")

    @property
    def rx(self) -> _Property[float]:
        """Positive horizontal radius of the diamond gradient in local units."""
        return self._coordinate("rx")

    @property
    def ry(self) -> _Property[float]:
        """Positive vertical radius of the diamond gradient in local units."""
        return self._coordinate("ry")


def _layer(value: Paint) -> ET.Element:
    if isinstance(value, str):
        return solid(value)._template
    if not isinstance(value, _Paint):
        raise TypeError("expected a color or a paint")
    return deepcopy(value._template)


def _stack(owner: ET.Element, fill: Fill) -> None:
    if isinstance(fill, (str, _Paint)):
        owner.append(_layer(fill))
        return
    field = "color" if owner.tag == "stroke" else "fill"
    values = _batch(field, fill, form="colors or paints")
    if not values:
        raise ValueError("a fill or stroke needs at least one paint")
    layers = []
    for i, value in enumerate(values):
        with _item(f"{field}[{i}]"):
            layers.append(_layer(value))
    owner.extend(layers)


def _fill(owner: ET.Element, fill: Fill) -> None:
    node = ET.Element("fill")
    _stack(node, fill)
    owner.append(node)


def _paints(owner: ET.Element, timed: _Clock) -> tuple[Layer, ...]:
    return tuple(Layer(p, timed) for p in owner.iterfind("fill/paint"))


def _add_paint(owner: ET.Element, timed: _Clock, value: Paint) -> Layer:
    node = _layer(value)
    fill = owner.find("fill")
    if fill is None:
        fill = ET.SubElement(owner, "fill")
    fill.append(node)
    return Layer(node, timed)


_width = partial(_number, "width", length=True)
_cap = partial(_choice, "cap", options=get_args(_Cap))
_join = partial(_choice, "join", options=get_args(_Join))


def _align(stroke: ET.Element, value: _Align) -> str:
    _choice("alignment", value, get_args(_Align))
    if value != "center" and stroke.find("brush") is not None:
        raise ValueError("a brushed stroke requires center alignment")
    return value


def _miter_limit(value: float) -> str:
    encoded = _number("miter limit", value)
    if value < 1:
        raise ValueError("miter limit must be at least one")
    return encoded


class Stroke(_Brushable):
    """A single outline with its own paint stack, optional artwork and trim."""

    __slots__ = ()

    @property
    def paints(self) -> tuple[Layer, ...]:
        """Stroke paint layers in drawing order, bottom first."""
        return tuple(Layer(p, self._timed) for p in self._stroke.iterfind("paint"))

    def add_paint(self, value: Paint) -> Layer:
        """Add one paint over this stroke's existing layers."""
        node = _layer(value)
        self._stroke.append(node)
        return Layer(node, self._timed)

    @property
    def color(self) -> _Keyable[str]:
        """The bottom layer's solid color."""
        return self.paints[0].color

    @property
    def width(self) -> _Property[float]:
        """Stroke width in local units, zero or greater. Also scales brush artwork."""
        return _Property(self._stroke, self._timed, "stroke-width", _width)

    @property
    def align(self) -> _HeldProperty[_Align]:
        """Stroke position relative to the contour. A brush requires center alignment."""
        return _HeldProperty(
            self._stroke, self._timed, "stroke-align", partial(_align, self._stroke)
        )

    @property
    def cap(self) -> _HeldProperty[_Cap]:
        """Use held keys to switch the ends of an open stroke."""
        return _HeldProperty(self._stroke, self._timed, "stroke-linecap", _cap)

    @property
    def join(self) -> _HeldProperty[_Join]:
        """Use held keys to switch how adjacent stroke segments meet."""
        return _HeldProperty(self._stroke, self._timed, "stroke-linejoin", _join)

    @property
    def miter_limit(self) -> _Property[float]:
        """Miter cutoff ratio for sharp joins. Must be at least 1."""
        return _Property(self._stroke, self._timed, "stroke-miterlimit", _miter_limit)

    def _trim(self, name: str) -> _Property[float]:
        node = self._stroke.find("trim")
        if node is None:
            raise ValueError("text and boolean strokes cannot be trimmed")
        return _Property(node, self._timed, name, partial(_progress, name, self._closed))

    @property
    def start(self) -> _Property[float]:
        """Trim start as a fraction of contour length. Open contours require [0, 1]."""
        return self._trim("start")

    @property
    def end(self) -> _Property[float]:
        """Trim end as a fraction of contour length. Closed contours can pass one lap."""
        return self._trim("end")


class _Painted:
    __slots__ = ()
    _root: ET.Element
    _timed: _Clock
    _closed: bool

    @property
    def paints(self) -> tuple[Layer, ...]:
        """Fill layers in drawing order, bottom first."""
        return _paints(self._root, self._timed)

    def add_paint(self, value: Paint) -> Layer:
        """Add one fill layer. Create the fill on the first call if omitted."""
        return _add_paint(self._root, self._timed, value)

    def stroke(
        self,
        color: Fill,
        *,
        width: float,
        cap: _Cap = "butt",
        join: _Join = "miter",
        align: _Align = "center",
        miter_limit: float | None = None,
        start: float | None = None,
        end: float | None = None,
    ) -> Stroke:
        """Layer a stroke. Start and end measure local arc length from 0 to 1.

        Pass a color string, one paint, or a nonempty list or tuple of either,
        bottom layer first.
        """
        node = ET.Element("stroke", {
            "stroke-width": _width(width),
            "stroke-linecap": _cap(cap),
            "stroke-linejoin": _join(join),
        })
        if _align(node, align) != "center":
            node.set("stroke-align", align)
        if miter_limit is not None:
            node.set("stroke-miterlimit", _miter_limit(miter_limit))
        if _geometry_of(self._root).tag in ("text", "boolean"):
            if start is not None or end is not None:
                raise ValueError("text and boolean strokes cannot be trimmed")
        else:
            ET.SubElement(
                node, "trim",
                start=_progress("start", self._closed, 0 if start is None else start),
                end=_progress("end", self._closed, 1 if end is None else end),
            )
        _stack(node, color)
        self._root.append(node)
        return Stroke(node, self._timed, self._closed)
