"""Painted image triangles, warp grids and clips on the same timeline."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass, replace
from functools import partial
from typing import get_args
from xml.etree import ElementTree as ET

from . import _geometry
from ._attachment import _Context, _Insertion, _check_id
from ._batches import _batch
from ._choices import MeshBlend
from ._properties import (
    _Clock, _HeldProperty, _Point, _Points, _Property, _choice, _integer, _number,
    _opacity, _pair, _positive_number,
)
from ._skin import _Skinnable
from ._transform import _Ordered
from .paint import _image_href

_Triangles = Sequence[tuple[int, int, int] | list[int]]
_blend = partial(_choice, "mesh blend mode", options=get_args(MeshBlend))


def _check_meshes(scene: ET.Element) -> None:
    """Also check the assembled scene when a composition joins layer stacks."""
    names: set[str] = set()
    for node in scene.iter():
        name = node.get("id")
        if node.tag in ("camera", "group", "morph", "mesh") and name is not None:
            if name in names:
                raise ValueError(f"duplicate scene ID {name!r}")
            names.add(name)


def _triangles(triangles: _Triangles, count: int) -> str:
    batch = _batch("triangles", triangles, form="index triples")
    if not batch:
        raise ValueError("a mesh needs at least one triangle")
    indices: list[str] = []
    for i, row in enumerate(batch):
        triple = _batch(f"triangles[{i}]", row, form="three point indices")
        if len(triple) != 3:
            raise TypeError(f"triangles[{i}] needs three point indices")
        for j, index in enumerate(triple):
            field = f"triangles[{i}][{j}]"
            indices.append(_integer(field, index))
            if index >= count:
                raise ValueError(f"{field} index {index} out of range for {count} points")
    return " ".join(indices)


class _Clippable:
    __slots__ = ()
    _root: ET.Element
    _context: _Context

    def clip(self, *meshes: _Mesh, invert: bool | None = None) -> None:
        """Keep the union of named meshes' paint, or its complement with invert=True.

        The source textures and point tracks remain live even at zero opacity.
        """
        if self._context.in_mask:
            raise ValueError("a clip cannot be inside a mask")
        if self._root.find("clip") is not None:
            raise ValueError("this drawable already has a clip")
        if not meshes:
            raise ValueError("a clip needs at least one named mesh")
        names: list[str] = []
        for mesh in meshes:
            if type(mesh) is not _Mesh:
                raise TypeError("a clip source must be a mesh handle")
            if mesh._context.scene is not self._context.scene:
                raise ValueError("the mesh must belong to this scene")
            if mesh._context.in_mask:
                raise ValueError("a clip cannot name a mesh inside a mask")
            if mesh._context.timeline is not self._context.timeline:
                raise ValueError("a clip cannot cross an inline sequence boundary")
            if mesh._root is self._root:
                raise ValueError("a mesh cannot clip itself")
            name = mesh._root.get("id")
            if name is None:
                raise ValueError("give the source mesh a name when creating it")
            if name in names:
                raise ValueError(f"mesh {name!r} is named twice")
            names.append(name)
        attrs = {"by": " ".join(names)}
        if invert is not None:
            if type(invert) is not bool:
                raise TypeError("invert must be a boolean")
            attrs["invert"] = "true" if invert else "false"
        ET.SubElement(self._root, "clip", attrs)


class _FixedPoints:
    """A mesh or warp preserves point correspondence, even on held keys."""

    __slots__ = ()
    _root: ET.Element
    _timed: _Clock

    def _encode_points(self, points: _Points) -> str:
        if "points" not in self._root.attrib:
            raise ValueError("supply a points base when creating the warp")
        encoded, given = _geometry._encoded_points(points)
        count = len(self._root.attrib["points"].split())
        if given != count:
            raise ValueError(f"a {self._root.tag} must keep all {count} points")
        return encoded

    @property
    def points(self) -> _Property[_Points]:
        """Move the corners while keeping the original point count and order."""
        return _Property(self._root, self._timed, "points", self._encode_points)


@dataclass(frozen=True, slots=True, eq=False)
class _Mesh(_FixedPoints, _Skinnable, _Clippable, _Ordered):
    _root: ET.Element
    _timed: _Clock
    _context: _Context

    @property
    def x(self) -> _Property[float]:
        """Move the whole mesh horizontally without editing its points."""
        return _Property(self._root, self._timed, "x", partial(_number, "x"))

    @property
    def y(self) -> _Property[float]:
        """Move the whole mesh vertically without editing its points."""
        return _Property(self._root, self._timed, "y", partial(_number, "y"))

    @property
    def opacity(self) -> _Property[float]:
        """Opacity of the textured mesh from 0 to 1."""
        return _Property(self._root, self._timed, "opacity", _opacity)

    @property
    def blend_mode(self) -> _HeldProperty[MeshBlend]:
        """Use held keys to switch how the mesh blends over earlier artwork."""
        return _HeldProperty(self._root, self._timed, "blend-mode", _blend)


class _Meshes(_Insertion):
    __slots__ = ()

    def mesh(
        self, href: str, *, points: _Points, triangles: _Triangles, name: str | None = None,
        at: _Point | None = None, opacity: float | None = None,
        blend_mode: MeshBlend | None = None, order: float | None = None,
    ) -> _Mesh:
        """Cut a still image into triangles. Each triple indexes points from zero.

        Give (x, y) pairs for points and index triples for triangles.
        Both inputs and their rows must be lists or tuples. Use name= to
        let another drawable clip by this mesh on the same timeline.
        """
        attrs = {"href": _image_href(href)}
        attrs["points"], count = _geometry._encoded_points(points)
        if count < 3:
            raise ValueError("a mesh needs at least three points")
        attrs["triangles"] = _triangles(triangles, count)
        if name is not None:
            attrs["id"] = _check_id(self._context.scene, name)
        if at is not None:
            attrs.update(_pair(("x", "y"), at))
        if opacity is not None:
            attrs["opacity"] = _opacity(opacity)
        if blend_mode is not None:
            attrs["blend-mode"] = _blend(blend_mode)
        if order is not None:
            attrs["order"] = _number("order", order)
        node = ET.Element("mesh", attrs)
        self._insert(node)
        return _Mesh(node, self._timed, self._context)


class _Warps(_Meshes):
    __slots__ = ()

    def warp(
        self, *, width: float, height: float, columns: int, rows: int,
        at: _Point | None = None, points: _Points | None = None,
    ) -> _geometry._Warp:
        """Bend meshes, groups of meshes and nested warps together.

        Count cells, then give corner points in parent coordinates row by row
        from the top left. Give a list or tuple of (x, y) pairs, each a list
        or tuple. Supply points explicitly to use keys or morphs.
        """
        attrs = {
            "width": _positive_number("width", width),
            "height": _positive_number("height", height),
        }
        for axis, cells in (("columns", columns), ("rows", rows)):
            if type(cells) is not int:
                raise TypeError(f"warp {axis} must be an integer")
            if not 1 <= cells <= 64:
                raise ValueError(f"warp {axis} must be in [1, 64]")
            attrs[axis] = str(cells)
        if at is not None:
            attrs.update(_pair(("x", "y"), at))
        if points is not None:
            attrs["points"], given = _geometry._encoded_points(points)
            count = (columns + 1) * (rows + 1)
            if given != count:
                raise ValueError(f"a warp of {columns} by {rows} cells needs {count} points")
        node = ET.Element("warp", attrs)
        self._insert(node)
        return _geometry._Warp(node, self._timed, replace(self._context, in_warp=True))
