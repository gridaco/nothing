"""Ordered image filters, an author's own shaders, backdrop blur and rectangle box shadows."""

from __future__ import annotations

from dataclasses import dataclass
from functools import partial
from xml.etree import ElementTree as ET

from ._properties import _Clock, _HeldProperty, _Keyable, _Property, _color, _number
from ._shader import _Shader, _Value, _shader

_sigma = partial(_number, "sigma", length=True)


def _inset(value: bool) -> str:
    if type(value) is not bool:
        raise TypeError("inset must be a boolean")
    return "true" if value else "false"


@dataclass(frozen=True, slots=True, eq=False)
class _Blur:
    _root: ET.Element
    _timed: _Clock

    @property
    def sigma(self) -> _Property[float]:
        """Gaussian standard deviation in local units, zero or greater."""
        return _Property(self._root, self._timed, "sigma", _sigma)


class _Shadow(_Blur):
    __slots__ = ()

    @property
    def color(self) -> _Keyable[str]:
        """Shadow color including its alpha."""
        return _Keyable(self._root, self._timed, "color", _color)

    @property
    def dx(self) -> _Property[float]:
        """Horizontal shadow offset in local units."""
        return _Property(self._root, self._timed, "dx", partial(_number, "dx"))

    @property
    def dy(self) -> _Property[float]:
        """Vertical shadow offset in local units."""
        return _Property(self._root, self._timed, "dy", partial(_number, "dy"))


class _BoxShadow(_Shadow):
    __slots__ = ()

    @property
    def spread(self) -> _Property[float]:
        """Signed expansion of the shadow in local units before blur."""
        return _Property(self._root, self._timed, "spread", partial(_number, "spread"))

    @property
    def inset(self) -> _HeldProperty[bool]:
        """Hold True to draw the shadow inside the box."""
        return _HeldProperty(self._root, self._timed, "inset", _inset)


def _shadow(tag: str, color: str, dx: float, dy: float, sigma: float) -> ET.Element:
    return ET.Element(
        tag, color=_color(color), dx=_number("dx", dx), dy=_number("dy", dy),
        sigma=_sigma(sigma),
    )


class _Filters:
    """The ordered operations on one finished picture, a drawable's or a camera's."""

    __slots__ = ()
    _root: ET.Element
    _timed: _Clock

    def _check_effect(self) -> None:
        """A placement can restrict edits during a dissolve."""

    def _append_filter(self, operation: ET.Element) -> None:
        self._check_effect()
        source = self._root.find("filter")
        if source is None:
            source = ET.SubElement(self._root, "filter")
        source.append(operation)

    def blur(self, sigma: float) -> _Blur:
        """Blur the result so far. Even a zero blur isolates the source."""
        operation = ET.Element("blur", sigma=_sigma(sigma))
        self._append_filter(operation)
        return _Blur(operation, self._timed)

    def drop_shadow(
        self, color: str, *, dx: float = 0, dy: float = 0, sigma: float = 0
    ) -> _Shadow:
        """Cast the current image's alpha onto a shadow behind it."""
        operation = _shadow("drop-shadow", color, dx, dy, sigma)
        self._append_filter(operation)
        return _Shadow(operation, self._timed)

    def inner_shadow(
        self, color: str, *, dx: float = 0, dy: float = 0, sigma: float = 0
    ) -> _Shadow:
        """Shade the inside of the current image, preserving its alpha."""
        operation = _shadow("inner-shadow", color, dx, dy, sigma)
        self._append_filter(operation)
        return _Shadow(operation, self._timed)

    def shader(self, href: str, /, **controls: _Value) -> _Shader:
        """Repaint the result so far with your own function in a WGSL file (provisional).

        Give the path relative to the .nothing file and a value for each
        control of the function by name, a number or a color. Keep the
        returned handle to key them. This call leaves the file closed. A
        missing or misspelled control shows when the drawing is checked or
        painted.

            pencil = knitter.shader("../looks/pencil.wgsl", amount=0, paper="#F6EFE0FF")
            pencil.amount.linear([(46, 0), (64, 1)], fill="freeze")
        """
        operation = _shader(href, controls)
        self._append_filter(operation)
        return _Shader(operation, self._timed)


class _Effects(_Filters):
    """What a drawable can do beyond the filter that it shares with a camera."""

    __slots__ = ()

    def backdrop_blur(self, sigma: float) -> _Blur:
        """Blur earlier painting under this shape or an explicit owner mask."""
        self._check_effect()
        if self._root.tag != "shape" and self._root.find("mask") is None:
            raise ValueError("backdrop blur on a group or sequence requires a mask")
        if self._root.find("backdrop-filter") is not None:
            raise ValueError("this drawable already has a backdrop blur")
        operation = ET.Element("blur", sigma=_sigma(sigma))
        ET.SubElement(self._root, "backdrop-filter").append(operation)
        return _Blur(operation, self._timed)


class _RectEffects(_Effects):
    __slots__ = ()

    def box_shadow(
        self, color: str, *, dx: float = 0, dy: float = 0, sigma: float = 0,
        spread: float = 0, inset: bool = False,
    ) -> _BoxShadow:
        """Shadow this rectangle's geometry, including when it has no fill."""
        node = _shadow("box-shadow", color, dx, dy, sigma)
        node.set("spread", _number("spread", spread))
        node.set("inset", _inset(inset))
        self._root.append(node)
        return _BoxShadow(node, self._timed)
