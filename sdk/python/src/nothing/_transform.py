"""Local transforms, coverage and blending shared by 2D drawables."""

from __future__ import annotations

from functools import partial
from struct import pack, unpack
from typing import Generic, Self, TypeVar, get_args
from xml.etree import ElementTree as ET

from . import _geometry
from ._attachment import _Context, _locator_value, _locators
from ._choices import DrawableBlend, MaskKind, SequenceBlend
from ._constraints import _check_constraints
from ._effects import _Effects
from ._properties import (
    _Clock, _HeldProperty, _Orient, _Point, _Property, _choice, _number, _opacity, _orient, _pair,
)
from ._skin import _check_skins

_Blend = DrawableBlend
_SequenceBlend = SequenceBlend
_Mode = TypeVar("_Mode", bound=str)


def _skew_x(value: float) -> str:
    encoded = _number("skew_x", value)
    if not -90 < unpack("f", pack("f", value))[0] < 90:
        raise ValueError("skew_x must stay strictly between -90 and 90 degrees")
    return encoded


def _blend_mode(tag: str, value: str) -> str:
    modes = _SequenceBlend if tag == "sequence" else _Blend
    return _choice(f"{tag} blend mode", value, get_args(modes))


def _transform_attrs(
    at: _Point, scale: _Point, rotation: float, opacity: float,
) -> dict[str, str]:
    return {
        **_pair(("translate-x", "translate-y"), at),
        **_pair(("scale-x", "scale-y"), scale),
        "rotate": _number("rotation", rotation),
        "opacity": _opacity(opacity),
    }


class _Transform:
    """Drawables share the enclosing scene's clock."""

    __slots__ = ()
    _root: ET.Element
    _timed: _Clock

    def _encode_transform(self, name: str, value: float) -> str:
        if name == "skew-x":
            return _skew_x(value)
        return _opacity(value) if name == "opacity" else _number(name, value)

    def _transform(self, name: str) -> _Property[float]:
        return _Property(self._root, self._timed, name, partial(self._encode_transform, name))

    @property
    def x(self) -> _Property[float]:
        """Horizontal translation in parent units. Key the position with x.linear or x.hold."""
        return self._transform("translate-x")

    @property
    def y(self) -> _Property[float]:
        """Vertical translation in parent units. Positive values move down."""
        return self._transform("translate-y")

    @property
    def scale_x(self) -> _Property[float]:
        """Horizontal scale factor about the pivot. A negative value mirrors the artwork."""
        return self._transform("scale-x")

    @property
    def scale_y(self) -> _Property[float]:
        """Vertical scale factor about the pivot. A negative value flips the artwork."""
        return self._transform("scale-y")

    @property
    def rotation(self) -> _Property[float]:
        """Rotation about the pivot in clockwise degrees."""
        return self._transform("rotate")

    @property
    def opacity(self) -> _Property[float]:
        """Opacity from 0 to 1. For a path mask, use alpha or luminance mode."""
        return self._transform("opacity")

    @property
    def pivot_x(self) -> _Property[float]:
        """Horizontal coordinate of the transform origin in local units."""
        return self._transform("pivot-x")

    @property
    def pivot_y(self) -> _Property[float]:
        """Vertical coordinate of the transform origin in local units."""
        return self._transform("pivot-y")

    @property
    def skew_x(self) -> _Property[float]:
        """Horizontal skew in degrees, strictly between −90 and 90."""
        return self._transform("skew-x")


def _check_order(
    scene: ET.Element, group: ET.Element, attrs: dict[str, str], *, adding: bool = False,
) -> None:
    if group.tag != "group" or not (adding or "order" in attrs
            or group.find("animate[@attributeName='order']") is not None
            or group.find("morph-target[@order]") is not None):
        return
    if "opacity" in attrs or attrs.get("blend-mode", "pass-through") != "pass-through":
        return
    for child in group:
        if child.tag in ("mask", "clip", "filter", "backdrop-filter"):
            return
        if child.tag == "animate" and child.get("attributeName") in ("opacity", "blend-mode"):
            return
        if child.tag == "morph-target" and "opacity" in child.attrib:
            return
    if "id" in attrs and any(
        attrs["id"] in pose.attrib["parts"].replace(",", " ").split() for pose in scene.iter("pose")
    ):
        return
    raise ValueError("order requires a group that composites, e.g. group(opacity=1)")


def _check_orders(scene: ET.Element) -> None:
    """Removing a group from a pose may leave it with no paint slot of its own."""
    for group in scene.iter("group"):
        _check_order(scene, group, group.attrib)


class _Ordered:
    __slots__ = ()
    _root: ET.Element
    _timed: _Clock

    def _encode_order(self, value: float) -> str:
        return _number("order", value)

    @property
    def order(self) -> _Property[float]:
        """Sort by sampled order in the paint scope. Higher values paint later."""
        return _Property(self._root, self._timed, "order", self._encode_order)


class _Drawable(_Transform, _Effects, _Ordered, Generic[_Mode]):
    """Transforms act on the assembled artwork. The pivot is in local units."""

    __slots__ = ()
    _context: _Context

    def _encode_order(self, value: float) -> str:
        self._check_effect()
        _check_order(self._context.scene, self._root, self._root.attrib, adding=True)
        return super()._encode_order(value)

    def _set_bases(self, attrs: dict[str, str]) -> None:
        # A locator or a scale can invalidate a bind. Moving an IK joint
        # can also collapse either link, even through an unnamed ancestor.
        original = self._root.attrib
        self._root.attrib = original | attrs
        try:
            locator = bool({"u", "v", "along", "vertex"}.intersection(attrs))
            if locator or "scale-x" in attrs:
                _check_skins(self._context.scene)
            if self._root.tag == "group" and (locator or {
                "pivot-x", "translate-x", "scale-x", "skew-x",
            }.intersection(attrs)):
                _check_constraints(self._context.scene)
        except Exception:
            self._root.attrib = original
            raise

    def mask(self, *, mode: MaskKind = "geometry") -> _geometry._Mask:
        """Add one local source, for example mask().circle(at=(0, 0), r=20)."""
        return _geometry._Mask(self._root, self._timed, self._context, mode, self._check_effect)

    def _check_locator(self) -> None:
        self._check_effect()

    def locate(
        self, *, u: float | None = None, v: float | None = None,
        along: float | None = None, vertex: float | None = None,
        orient: _Orient | None = None,
    ) -> Self:
        """Set bases on the enclosing shape or scene. Choose bounds, along or vertex."""
        self._check_locator()
        attrs = _locators(self._context.host, u, v, along, vertex, orient, self._root)
        self._set_bases(attrs)
        return self

    def _encode_locator(self, name: str, value: float) -> str:
        self._check_locator()
        if name not in self._root.attrib:
            raise ValueError(f"a {name} track requires a base, set locate({name}=...) first")
        return _locator_value(self._context.host, name, value, animated=True)

    def _locator(self, name: str) -> _Property[float]:
        return _Property(self._root, self._timed, name, partial(self._encode_locator, name))

    @property
    def u(self) -> _Property[float]:
        """Horizontal share of host bounds, measured from the left."""
        return self._locator("u")

    @property
    def v(self) -> _Property[float]:
        """Vertical share of host bounds, measured from the top."""
        return self._locator("v")

    @property
    def along(self) -> _Property[float]:
        """Distance as a fraction of host contour length. Closed contours wrap."""
        return self._locator("along")

    @property
    def vertex(self) -> _Property[float]:
        """Vertex index plus the fraction of the stretch to the next vertex."""
        return self._locator("vertex")

    def _encode_orient(self, value: _Orient) -> str:
        self._check_locator()
        if value == "auto" and not {"vertex", "along"}.intersection(self._root.attrib):
            raise ValueError("orient='auto' requires along or vertex")
        return _orient(value)

    @property
    def orient(self) -> _HeldProperty[_Orient]:
        """Switch between no facing and the host contour's direction."""
        return _HeldProperty(self._root, self._timed, "orient", self._encode_orient)

    def _encode_blend(self, mode: _Mode) -> str:
        self._check_effect()
        return _blend_mode(self._root.tag, mode)

    @property
    def blend_mode(self) -> _HeldProperty[_Mode]:
        """Switch how this drawable blends over the preceding artwork."""
        return _HeldProperty(self._root, self._timed, "blend-mode", self._encode_blend)

    def transform(
        self,
        *,
        at: _Point | None = None,
        scale: _Point | None = None,
        rotation: float | None = None,
        pivot: _Point | None = None,
        skew_x: float | None = None,
        opacity: float | None = None,
        blend_mode: _Mode | None = None,
        order: float | None = None,
    ) -> Self:
        """Set just these base values, keeping all tracks. Angles are in degrees."""
        self._check_effect()
        attrs: dict[str, str] = {}
        if at is not None:
            attrs.update(_pair(("translate-x", "translate-y"), at))
        if scale is not None:
            attrs.update(_pair(("scale-x", "scale-y"), scale))
        if rotation is not None:
            attrs["rotate"] = _number("rotation", rotation)
        if pivot is not None:
            attrs.update(_pair(("pivot-x", "pivot-y"), pivot))
        if skew_x is not None:
            attrs["skew-x"] = _skew_x(skew_x)
        if opacity is not None:
            attrs["opacity"] = _opacity(opacity)
        if blend_mode is not None:
            attrs["blend-mode"] = self._encode_blend(blend_mode)
        if order is not None:
            attrs["order"] = _number("order", order)
        _check_order(self._context.scene, self._root, self._root.attrib | attrs)
        self._set_bases(attrs)
        return self
