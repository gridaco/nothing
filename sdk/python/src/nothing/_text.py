"""Literal mixed content, independent font inheritance and paragraph tracks."""

from __future__ import annotations

import re
from dataclasses import dataclass
from functools import partial
from typing import get_args
from xml.etree import ElementTree as ET

from ._attachment import _geometry_of
from ._batches import _pair_values
from ._choices import TextAnchor, TextDirection
from ._properties import (
    _Clock, _HeldProperty, _Keyable, _Point, _Property, _choice, _integer, _line, _number,
    _positive_number, _size,
)
from .paint import Fill, Layer, Paint, _add_paint, _fill, _paints

_Baseline = _Point | tuple[float | None, float | None]
_anchor = partial(_choice, "anchor", options=get_args(TextAnchor))
_direction = partial(_choice, "direction", options=get_args(TextDirection))
_inline_size = partial(_positive_number, "inline_size")
_line_height = partial(_positive_number, "line_height")


def _copy(value: str) -> str:
    if type(value) is not str:
        raise TypeError("copy must be a string")
    if re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]", value):
        raise ValueError("copy must be valid XML character data")
    return value


def _font(value: str) -> str:
    if not _line("font", value).strip():
        raise ValueError("font must name a family")
    return value


def _weight(value: int) -> str:
    face = _integer("weight", value, 1)
    if value > 1000:
        raise ValueError("weight must be in [1, 1000]")
    return face


def _paragraph(
    copy: str, at: _Baseline | None, font: str, size: float, weight: int | None,
    anchor: TextAnchor | None, direction: TextDirection | None,
    inline_size: float | None, line_height: float | None,
) -> ET.Element:
    attrs: dict[str, str] = {}
    if at is not None:
        pair = _pair_values("x and y", at)
        for axis, value in zip(("x", "y"), pair):
            if value is not None:
                attrs[axis] = _number(axis, value)
    attrs["font-family"] = _font(font)
    attrs["font-size"] = _size(size)
    if weight is not None:
        attrs["font-weight"] = _weight(weight)
    if anchor is not None:
        attrs["text-anchor"] = _anchor(anchor)
    if direction is not None:
        attrs["direction"] = _direction(direction)
    if inline_size is not None:
        attrs["inline-size"] = _inline_size(inline_size)
    if line_height is not None:
        attrs["line-height"] = _line_height(line_height)
    text = ET.Element("text", attrs)
    text.text = _copy(copy)
    return text


class _TextRun:
    __slots__ = ()
    _root: ET.Element
    _timed: _Clock

    @property
    def _text(self) -> ET.Element:
        return self._root if self._root.tag == "span" else _geometry_of(self._root)

    def _encode_copy(self, copy: str) -> str:
        # A caller can save a value handle before appending the first span.
        if self._text.find("span") is not None:
            raise ValueError("use value.hold on a text or span without child spans")
        return _copy(copy)

    @property
    def value(self) -> _HeldProperty[str]:
        """Replace the literal copy of a text or span without child spans."""
        return _HeldProperty(self._text, self._timed, "value", self._encode_copy)

    @property
    def font(self) -> _HeldProperty[str]:
        """Switch the requested family. Spans inherit each idle, omitted field."""
        return _HeldProperty(self._text, self._timed, "font-family", _font)

    @property
    def size(self) -> _Property[float]:
        """Animate font size in local units."""
        return _Property(self._text, self._timed, "font-size", _size)

    @property
    def weight(self) -> _HeldProperty[int]:
        """Switch the requested face weight between integers from 1 to 1000."""
        return _HeldProperty(self._text, self._timed, "font-weight", _weight)

    def append(self, copy: str) -> None:
        """Add plain copy after the last span in this run, with no separator."""
        literal = _copy(copy)
        text = self._text
        if len(text):
            text[-1].tail = (text[-1].tail or "") + literal
        else:
            text.text = (text.text or "") + literal

    def span(
        self, copy: str, *, font: str | None = None, size: float | None = None,
        weight: int | None = None, fill: Fill | None = None,
    ) -> _Span:
        """Append a run. Each omitted field follows the nearest enclosing style."""
        if self.value._track() is not None:
            raise ValueError("cannot append a span to a run with a value track")
        span = ET.Element("span")
        span.text = _copy(copy)
        if font is not None:
            span.set("font-family", _font(font))
        if size is not None:
            span.set("font-size", _size(size))
        if weight is not None:
            span.set("font-weight", _weight(weight))
        if fill is not None:
            _fill(span, fill)
        self._text.append(span)
        return _Span(span, self._timed)


@dataclass(frozen=True, slots=True, eq=False)
class _Span(_TextRun):
    """A nested run with independent copy, font and fill tracks."""

    _root: ET.Element
    _timed: _Clock

    @property
    def paints(self) -> tuple[Layer, ...]:
        """Only this span's own fill layers, in paint order."""
        return _paints(self._text, self._timed)

    def add_paint(self, value: Paint) -> Layer:
        """Start a local fill or add a paint over this span's existing fill."""
        return _add_paint(self._text, self._timed, value)

    @property
    def fill(self) -> _Keyable[str]:
        """Animate paints[0].color. The bottom local layer must be solid."""
        if not self.paints:
            raise ValueError("span inherits its fill, supply fill= or use add_paint first")
        return self.paints[0].color


class _Paragraph(_TextRun):
    __slots__ = ()

    @property
    def baseline_x(self) -> _Property[float]:
        """Horizontal anchor of each line in text geometry coordinates."""
        return _Property(self._text, self._timed, "x", partial(_number, "x"))

    @property
    def baseline_y(self) -> _Property[float]:
        """First baseline in text geometry coordinates."""
        return _Property(self._text, self._timed, "y", partial(_number, "y"))

    @property
    def direction(self) -> _HeldProperty[TextDirection]:
        """Set the base direction for bidirectional layout."""
        return _HeldProperty(self._text, self._timed, "direction", _direction)

    @property
    def anchor(self) -> _HeldProperty[TextAnchor]:
        """Align each line by start, middle or end."""
        return _HeldProperty(self._text, self._timed, "text-anchor", _anchor)

    @property
    def inline_size(self) -> _Property[float]:
        """Animate the soft wrapping width supplied as inline_size=."""
        if "inline-size" not in self._text.attrib:
            raise ValueError("an inline-size track requires an inline_size base on text")
        return _Property(self._text, self._timed, "inline-size", _inline_size)

    @property
    def line_height(self) -> _Property[float]:
        """Distance between baselines. The default follows sampled text size."""
        return _Property(self._text, self._timed, "line-height", _line_height)
