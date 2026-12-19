"""Host geometry and clock scope for nested drawables."""

from __future__ import annotations

from dataclasses import dataclass
from typing import TYPE_CHECKING
from xml.etree import ElementTree as ET

import nothing

from ._path import _parse
from ._properties import _Clock, _Orient, _identifier, _number, _orient

if TYPE_CHECKING:
    import nothing._geometry


@dataclass(frozen=True, slots=True)
class _Context:
    """Groups and inline timelines pass on the nearest geometry unchanged."""

    scene: ET.Element
    host: ET.Element
    timeline: ET.Element | None = None
    in_mask: bool = False
    in_warp: bool = False


class _Insertion:
    """Construct and validate a complete child before publishing it to the owner."""

    __slots__ = ()
    _root: ET.Element
    _timed: _Clock
    _context: _Context

    def _insert(self, node: ET.Element) -> None:
        self._root.append(node)


def _check_id(scene: ET.Element, name: str) -> str:
    _identifier("scene ID", name)
    if any(node.tag != "action" and node.get("id") == name for node in scene.iter()):
        raise ValueError(f"duplicate scene ID {name!r}")
    return name


_PLACEMENT_CHILDREN = {"mask", "filter", "backdrop-filter"}


def _on_timeline(root: ET.Element, owner: ET.Element) -> bool:
    """Search this timeline. A sequence's mask and effects use the placement clock."""
    return root is owner or any(
        _on_timeline(child, owner) for child in root
        if root.tag != "sequence" or child.tag in _PLACEMENT_CHILDREN
    )


def _lineage(parents: dict[ET.Element, ET.Element], node: ET.Element) -> tuple[ET.Element, ...]:
    """Walk outward on this clock, stopping before the timeline's root."""
    path: list[ET.Element] = []
    while (parent := parents.get(node)) is not None and parent.tag != "scene":
        if parent.tag == "sequence" and node.tag not in _PLACEMENT_CHILDREN:
            break
        path.append(parent)
        node = parent
    return tuple(path)


def _ancestors(scene: ET.Element, node: ET.Element) -> tuple[ET.Element, ...]:
    return _lineage({child: parent for parent in scene.iter() for child in parent}, node)


def _group_id(context: _Context, group: nothing._geometry._Group, *, bone: bool = True) -> str:
    """Resolve a live handle. Poses allow groups attached to shapes and locators."""
    if not isinstance(group, nothing._geometry._Group):
        raise TypeError("expected a group handle")
    if group._context.scene is not context.scene:
        raise ValueError("the group must belong to this scene")
    if group._context.timeline is not context.timeline:
        raise ValueError("a group reference cannot cross an inline sequence boundary")
    if group.name is None:
        raise ValueError("give the referenced group a name when creating it")
    if bone:
        if group._context.host is not context.scene:
            raise ValueError(f"group {group.name!r} is inside a shape")
        for node in (group._root, *_ancestors(context.scene, group._root)):
            if {"u", "v", "along", "vertex"}.intersection(node.attrib):
                raise ValueError(f"group {group.name!r} is placed by a locator")
    return group.name


def _geometry_of(shape: ET.Element) -> ET.Element:
    # Attached shapes, groups and sequences can precede the geometry.
    return next(child for child in shape if child.tag not in ("shape", "group", "sequence"))


def _locator_value(host: ET.Element, name: str, value: float, *, animated: bool = False) -> str:
    if name in ("u", "v"):
        return _number(name, value)
    closed = host.tag not in ("line", "polyline")
    count = 0
    if host.tag == "line":
        count = 2
    elif host.tag in ("polyline", "polygon"):
        count = len(host.attrib["points"].split())
    elif host.tag == "path":
        path = _parse(host.attrib["d"])
        if not path.single:
            raise ValueError(f"{name} requires a single contour")
        closed, count = path.closed, path.vertices
    elif host.tag in ("text", "boolean"):
        raise ValueError(f"{host.tag} has no contour for {name}")
    if name == "vertex" and not count:
        raise ValueError(f"{host.tag} has no vertices")
    encoded = _number(name, value)
    limit = 1 if name == "along" else count - 1
    if closed or 0 <= value <= limit:
        return encoded

    # A held geometry key can add vertices or close the path. Host and
    # locator clocks can differ, so only the reader can check each sample.
    if animated and host.tag == "polyline" and name == "vertex":
        for key in host.iterfind("animate[@attributeName='points']/key"):
            limit = max(limit, len(key.attrib["value"].split()) - 1)
    if animated and host.tag == "path":
        for key in host.iterfind("animate[@attributeName='d']/key"):
            path = _parse(key.attrib["value"])
            if not path.single:
                continue
            if path.closed:
                return encoded
            if name == "vertex":
                limit = max(limit, path.vertices - 1)
    if not 0 <= value <= limit:
        raise ValueError(f"{name} must be in [0, {limit}] on this open contour")
    return encoded


def _locators(
    host: ET.Element, u: float | None, v: float | None, along: float | None,
    vertex: float | None, orient: _Orient | None, existing: ET.Element | None = None,
) -> dict[str, str]:
    attrs = {
        name: _locator_value(host, name, value)
        for name, value in (("u", u), ("v", v), ("along", along), ("vertex", vertex))
        if value is not None
    }
    if orient is not None:
        attrs["orient"] = _orient(orient)
    merged = attrs if existing is None else existing.attrib | attrs
    if sum(("u" in merged or "v" in merged, "along" in merged, "vertex" in merged)) > 1:
        raise ValueError("choose one locator: u and/or v, along, or vertex")
    if merged.get("orient") == "auto" and "along" not in merged and "vertex" not in merged:
        raise ValueError("orient='auto' requires along or vertex")
    return attrs
