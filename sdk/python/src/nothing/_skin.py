"""Bind authored contour or mesh points to groups on their own timeline."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from xml.etree import ElementTree as ET

from . import _geometry
from ._attachment import _Context, _geometry_of, _group_id, _lineage
from ._batches import _batch, _item
from ._path import _parse
from ._properties import _number

_Weights = Sequence[Sequence[float]]


def _weights(rows: _Weights, count: int, columns: int) -> str:
    matrix = _batch("skin weights", rows, form="weight rows")
    if len(matrix) != count:
        raise ValueError(f"expected {count} weight rows, one per point including curve handles")
    encoded: list[str] = []
    for index, row in enumerate(matrix):
        field = f"weights[{index}]"
        values = _batch(field, row, form="nonnegative numbers")
        if len(values) != columns:
            raise ValueError(f"{field} needs {columns} weights, one per bone")
        encoded.extend(_number(f"{field}[{i}]", v, length=True) for i, v in enumerate(values))
        if not 0.999 - 1e-9 <= sum(values) <= 1.001 + 1e-9:
            raise ValueError(f"{field} must sum to 1 within 0.001")
    return " ".join(encoded)


def _check_rest(
    parents: dict[ET.Element, ET.Element], owner: ET.Element, label: str,
) -> None:
    for node in (owner, *_lineage(parents, owner)):
        if {"u", "v", "along", "vertex"}.intersection(node.attrib):
            raise ValueError(f"{label} cannot be placed by a locator")
        for axis in ("scale-x", "scale-y"):
            # Only a known collapse is local. A morph can change the rest
            # scale at Base. Nothing evaluates that pose and the final matrix.
            if float(node.get(axis, "1")) == 0 and node.find(f"morph-target[@{axis}]") is None:
                raise ValueError(f"{label} has a singular rest map (zero {axis})")


def _check_skins(scene: ET.Element) -> None:
    """Recheck mutable ancestor transforms after edits and on a frozen revision."""
    if scene.find(".//skin") is None:
        return
    parents = {child: parent for parent in scene.iter() for child in parent}
    groups = {node.get("id"): node for node in scene.iter("group")}
    for skin in scene.iter("skin"):
        _check_rest(parents, parents[skin], "skinned artwork")
        for name in skin.attrib["bones"].split():
            _check_rest(parents, groups[name], f"bone {name!r}")


@dataclass(frozen=True, slots=True, eq=False)
class _Skin:
    _owner: ET.Element
    _node: ET.Element
    _context: _Context

    def rebind(self, *bones: _geometry._Group, weights: _Weights | None = None) -> None:
        """Replace the whole bind atomically. Omit weights for one rigid bone.

        Supply a list or tuple of weight rows, one per point. Each row is
        a list or tuple of nonnegative numbers in bone order, summing to 1.
        """
        if not bones:
            raise ValueError("a skin needs at least one named bone")
        groups: dict[str, _geometry._Group] = {}
        for i, bone in enumerate(bones):
            with _item(f"bones[{i}]"):
                name = _group_id(self._context, bone)
                if name in groups:
                    raise ValueError(f"a skin can name bone {name!r} only once")
                groups[name] = bone
        geometry = self._owner
        field = "d" if geometry.tag == "path" else "points"
        if geometry.find(f"animate[@attributeName='{field}']") is not None:
            raise ValueError(f"a skinned {geometry.tag} cannot have a {field} track")
        base = geometry.attrib[field]
        count = _parse(base).skin_points if field == "d" else len(base.split())
        attrs = {"bones": " ".join(groups)}
        if weights is not None:
            attrs["weights"] = _weights(weights, count, len(bones))
        elif len(bones) != 1:
            raise ValueError("supply weight rows when binding to multiple bones")
        parents = {child: parent for parent in self._context.scene.iter() for child in parent}
        _check_rest(parents, geometry, "skinned artwork")
        for name, bone in groups.items():
            _check_rest(parents, bone._root, f"bone {name!r}")
        self._node.attrib = attrs


class _Skinnable:
    __slots__ = ()
    _root: ET.Element
    _context: _Context

    def skin(self, *bones: _geometry._Group, weights: _Weights | None = None) -> _Skin:
        """Bind each point to named groups, including curve handles in source order.

        Supply a list or tuple of weight rows, one per point. Each row is
        a list or tuple of nonnegative numbers in bone order, summing to 1.
        Omit weights for one bone. Keep the return value to rebind.
        Morph targets apply before skinning.
        """
        geometry = self._root if self._root.tag == "mesh" else _geometry_of(self._root)
        if geometry.find("skin") is not None:
            raise ValueError("this artwork already has a skin. Use the binding's rebind method.")
        binding = _Skin(geometry, ET.Element("skin"), self._context)
        binding.rebind(*bones, weights=weights)
        geometry.append(binding._node)
        return binding
