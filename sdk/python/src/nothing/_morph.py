"""Group controls, absolute property targets, corrective weights and linked poses."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from graphlib import CycleError, TopologicalSorter
from typing import Generic, TypeVar, get_args
from xml.etree import ElementTree as ET

from . import _constraints, _geometry
from ._attachment import _Context, _check_id, _group_id, _on_timeline
from ._batches import _batch, _item, _pair_values, _snapshot
from ._choices import CombineOperation
from ._path import _parse
from ._properties import _Clock, _Keyable, _Points, _Property, _choice, _number, _span
from .animation import _Address, _Seconds, seconds

_T = TypeVar("_T")
_Parts = Sequence["_geometry._Group | Sequence[_geometry._Group]"]


def _reach(morph: _Morph, owner: ET.Element) -> str:
    if not isinstance(morph, _Morph):
        raise TypeError("use a morph handle from group.morph")
    if not _on_timeline(morph._group, owner):
        raise ValueError(f"morph {morph.name!r} needs an enclosing group on the same timeline")
    return morph.name


def _corrected(node: ET.Element) -> bool:
    return node.find("drive") is not None or node.find("combine") is not None


def _check_weights(scene: ET.Element) -> None:
    """Check new links in either order, including a new writer of an existing input."""
    morphs = {m.attrib["id"]: m for m in scene.iter("morph")}
    outputs: set[str] = set()
    for spring in scene.iter("spring"):
        for name in spring.get("morphs", "").split():
            if name in outputs:
                raise ValueError(f"morph {name!r} already has a spring writer")
            node = morphs[name]
            if "weight" in node.attrib or len(node):
                raise ValueError(
                    f"spring output {name!r} cannot have a weight, keys, drive or combine"
                )
            outputs.add(name)
    for link in scene.iter():
        if link.tag in ("pose", "input"):
            name = link.attrib["morph"]
            if name in outputs or _corrected(morphs[name]):
                raise ValueError(f"{link.tag} needs a keyed morph, {name!r} has another writer")


def _check_cycles(scene: ET.Element) -> None:
    dependencies: dict[str, list[str]] = {}
    for node in scene.iter("morph"):
        for child in node:
            if child.tag == "drive":
                dependencies[node.attrib["id"]] = child.get("morph", "").split()
            elif child.tag == "combine":
                dependencies[node.attrib["id"]] = child.attrib["morphs"].split()
    try:
        TopologicalSorter(dependencies).prepare()
    except CycleError as error:
        raise ValueError(f"morph cycle: {' -> '.join(error.args[1])}") from error


def _check_corrective(owner: ET.Element, name: str, readers: set[ET.Element]) -> None:
    if name in ("opacity", "order", "points") or owner.tag in {
        "rect", "circle", "ellipse", "line", "path",
    }:
        return
    if owner.tag == "group" and name not in ("u", "v", "along", "vertex"):
        if owner in readers:
            raise ValueError("a corrective cannot move a group read by a drive, IK or spring")
        return
    raise ValueError(f"a driven or combined morph cannot set {owner.tag}.{name}")


def _check_correctives(scene: ET.Element) -> None:
    """A new angle reader may also restrict older targets on its ancestors."""
    corrected = {m.attrib["id"] for m in scene.iter("morph") if _corrected(m)}
    if not corrected:
        return
    readers = _constraints._read_groups(scene)
    for owner in scene.iter():
        for target in owner.iterfind("morph-target"):
            if target.get("morph") in corrected:
                for name in target.attrib:
                    if name not in ("at", "morph"):
                        _check_corrective(owner, name, readers)


def _curve(source: str, pairs: _Points) -> dict[str, str]:
    field = "angle in degrees" if source == "angle" else "input weight"
    rows = _batch("curve", pairs, form=f"({field}, weight) pairs")
    if len(rows) < 2:
        raise ValueError("a drive curve needs at least two (input, weight) pairs")
    inputs: list[str] = []
    weights: list[str] = []
    for i, pair in enumerate(rows):
        value, weight = _pair_values(f"curve[{i}] ({field}, weight)", pair)
        address = _number(f"curve[{i}] {field}", value)
        if source == "angle" and not -180 <= value <= 180:
            raise ValueError(f"curve[{i}] angle must be in [-180, 180] degrees")
        if inputs and float(value) <= float(inputs[-1]):
            raise ValueError(f"curve[{i}] {field} must be greater than {inputs[-1]}")
        inputs.append(address)
        weights.append(_number(f"curve[{i}] output weight", weight))
    return {source: " ".join(inputs), "weight": " ".join(weights)}


@dataclass(frozen=True, slots=True, eq=False)
class _Morph:
    """A named control declared on one group. Its weight has one source."""

    _node: ET.Element
    _group: ET.Element
    _context: _Context
    _timed: _Clock

    @property
    def name(self) -> str:
        """Identifier of this morph within its scene."""
        return self._node.attrib["id"]

    def _encode_weight(self, value: float) -> str:
        if _corrected(self._node):
            raise ValueError(f"morph {self.name!r} already has a drive or combine")
        springs = self._context.scene.iter("spring")
        if any(self.name in s.get("morphs", "").split() for s in springs):
            raise ValueError(f"morph {self.name!r} is written by a spring")
        return _number("weight", value)

    @property
    def weight(self) -> _Keyable[float]:
        """Animate this control. Bounds clamp sampled keys without changing their values."""
        return _Keyable(self._node, self._timed, "weight", self._encode_weight)

    def set_weight(self, value: float) -> None:
        """Replace just the base weight. Keep all keys and targets."""
        encoded = self._encode_weight(value)
        attrs = self._node.attrib
        if "min" in attrs and not float(attrs["min"]) <= float(value) <= float(attrs["max"]):
            raise ValueError(f"base weight must be within [{attrs['min']}, {attrs['max']}]")
        self._node.set("weight", encoded)

    def input(self, *, x: float = 0, y: float = 0, angle: float = 0) -> _constraints._SpringInput:
        """Supply movement in root units and rotation in degrees per unit of weight."""
        return _constraints._SpringInput(self, x, y, angle)

    def _supply(self, source: ET.Element) -> None:
        if "weight" in self._node.attrib or len(self._node):
            raise ValueError(f"morph {self.name!r} already has a weight, keys, drive or combine")
        if "min" in self._node.attrib:
            raise ValueError("a driven or combined morph cannot have a parameter range")
        scene = self._context.scene
        self._node.append(source)
        try:
            _check_weights(scene)
            _check_cycles(scene)
            _check_correctives(scene)
            if "angle" in source.attrib:
                _constraints._check_constraints(scene)
        except Exception:
            self._node.remove(source)
            raise

    def drive_angle(self, start: _geometry._Group, end: _geometry._Group, curve: _Points) -> None:
        """Map the angle from start to end through at least two (degrees, weight) pairs.

        Use a list or tuple for the curve and each pair. Angles must increase
        strictly within [-180, 180] degrees.
        """
        self._supply(ET.Element("drive", {
            "from": _group_id(self._context, start),
            "to": _group_id(self._context, end),
            **_curve("angle", curve),
        }))

    def drive_weight(self, source: _Morph, curve: _Points) -> None:
        """Map another control through at least two (input weight, output weight) pairs.

        Use a list or tuple for the curve and each pair. Input weights must
        increase strictly.
        """
        name = _reach(source, self._group)
        self._supply(ET.Element("drive", {"morph": name, **_curve("weight-at", curve)}))

    def combine(self, morphs: Sequence[_Morph], *, by: CombineOperation) -> None:
        """Take the min or product of a list or tuple of two or more morph handles.

        Repeating one is allowed.
        """
        sources = _batch("morphs", morphs, form="morph handles")
        if len(sources) < 2:
            raise ValueError("combine needs at least two morph handles")
        names = []
        for i, morph in enumerate(sources):
            with _item(f"morphs[{i}]"):
                names.append(_reach(morph, self._group))
        operation = _choice("combine by", by, get_args(CombineOperation))
        self._supply(ET.Element("combine", morphs=" ".join(names), by=operation))


@dataclass(frozen=True, slots=True, eq=False)
class _Target(Generic[_T]):
    """One property at one weight, even when several share the same stop."""

    _node: ET.Element
    _prop: _Property[_T]

    def set(self, value: _T) -> None:
        """Revise only this value. Keep all other stops, targets, bases and keys."""
        owner, name = self._prop._owner, self._prop._name
        try:
            encoded = self._prop._encode(value)
            if name == "d":
                base, target = _parse(owner.attrib["d"]), _parse(encoded)
                if base.commands != target.commands:
                    raise ValueError("match the base path's commands and coordinate modes")
                if base.flags != target.flags:
                    raise ValueError("path arc flags must match the base")
            if name == "points" and len(owner.attrib[name].split()) != len(encoded.split()):
                raise ValueError("match the base point count")
        except (TypeError, ValueError) as error:
            attrs = self._node.attrib
            where = f"{owner.tag}.{name} target of {attrs['morph']!r} at {attrs['at']}"
            raise type(error)(f"{where}: {error}") from error
        self._node.set(name, encoded)


def _target(prop: _Property[_T], morph: _Morph, value: _T, at: float) -> _Target[_T]:
    owner, name = prop._owner, prop._name
    control = _reach(morph, owner)
    weight = _number("morph stop", at)
    if not 0 < at <= 1:
        raise ValueError("a morph stop must be greater than 0 and at most 1")
    if prop._track() is not None:
        raise ValueError(f"{owner.tag}.{name} already has a track and cannot take targets")
    if name not in owner.attrib and (
        name in {"u", "v", "along", "vertex", "points", "d"}
        or name in {"font-size", "inline-size", "line-height"}
        or name.startswith("corner-") and name != "corner-radius"
        or owner.tag == "gradient"
    ):
        raise ValueError(f"{owner.tag}.{name} needs an authored base for a morph target")
    if _corrected(morph._node):
        _check_corrective(owner, name, _constraints._read_groups(morph._context.scene))
    stops = {
        float(node.attrib["at"]): node
        for node in owner.iterfind("morph-target") if node.get("morph") == control
    }
    if at < 1 and (1 not in stops or name not in stops[1].attrib):
        raise ValueError(f"set the {name} target of {control!r} at 1 before adding an in-between")
    stop = stops.get(at)
    if stop is None:
        stop = ET.Element("morph-target", morph=control, at=weight)
    if name in stop.attrib:
        raise ValueError(f"{name} already has a target for {control!r} at {at}. Call set on it.")
    handle = _Target(stop, prop)
    handle.set(value)
    if at not in stops:
        owner.append(stop)
    return handle


@dataclass(frozen=True, slots=True, eq=False)
class _Pose:
    _node: ET.Element
    _context: _Context
    _timed: _Clock

    def set_fade(self, duration: _Address) -> None:
        """Set the fade in frames or exact seconds. Zero cuts immediately."""
        span = _span("pose fade", duration)
        if self._timed is None and not isinstance(duration, _Seconds):
            raise ValueError("pose fades in frames require a scene fps or use seconds(...)")
        self._node.set("fade", span)

    def set_parts(self, parts: _Parts) -> None:
        """Relink a list or tuple of at least two parts.

        Each part is a named group handle or a nonempty, reusable sequence
        of group handles that fade together.
        """
        selections = _batch("parts", parts, form="pose parts")
        if len(selections) < 2:
            raise ValueError("a pose needs at least two parts")
        used = {
            name for p in self._context.scene.iter("pose") if p is not self._node
            for name in p.attrib["parts"].replace(",", " ").split()
        }
        links: list[str] = []
        for i, part in enumerate(selections):
            field = f"parts[{i}]"
            if isinstance(part, (str, bytes, bytearray, memoryview)):
                raise TypeError(f"{field} needs a group handle or a sequence of group handles")
            if isinstance(part, Sequence):
                groups = _snapshot(field, part)
                grouped = True
            else:
                groups = (part,)
                grouped = False
            if not groups:
                raise ValueError(f"{field} needs at least one group")
            names: list[str] = []
            for j, group in enumerate(groups):
                with _item(f"{field}[{j}]" if grouped else field):
                    name = _group_id(self._context, group, bone=False)
                    if name in used:
                        raise ValueError(f"group {name!r} is already in a pose")
                names.append(name)
                used.add(name)
            links.append(",".join(names))
        previous = self._node.get("parts")
        self._node.set("parts", " ".join(links))
        if previous is not None:
            from ._transform import _check_orders

            # A pose may have been the only thing making a group composite.
            try:
                _check_orders(self._context.scene)
            except Exception:
                self._node.set("parts", previous)
                raise


class _Morphs:
    __slots__ = ()
    _root: ET.Element
    _context: _Context
    _timed: _Clock

    def morph(
        self, name: str, *, weight: float | None = None, min: float | None = None,
        max: float | None = None,
    ) -> _Morph:
        """Declare one control here. Both bounds together expose a host parameter.

        Omit weight for a drive, combine or spring. Bounds on a spring output
        clamp its result and keep it under the spring's control.
        """
        node = ET.Element("morph", id=_check_id(self._context.scene, name))
        if min is not None or max is not None:
            if min is None or max is None:
                raise ValueError("a parameter needs both min and max")
            node.set("min", _number("min", min))
            node.set("max", _number("max", max))
            if float(min) >= float(max):
                raise ValueError("min must be less than max")
        control = _Morph(node, self._root, self._context, self._timed)
        if weight is not None:
            control.set_weight(weight)
        self._root.append(node)
        return control

    def pose(
        self, morph: _Morph, *, parts: _Parts, fade: _Address = seconds(1, 2),
    ) -> _Pose:
        """Cross-fade named groups by keyed weight, counting from zero.

        Pass a list or tuple of at least two parts. A part is a named group
        handle or a nonempty, reusable sequence of them. Use parts=[a, (b, c)]
        to show b and c together at weight 1.
        """
        node = ET.Element("pose", morph=_reach(morph, self._root))
        pose = _Pose(node, self._context, self._timed)
        pose.set_parts(parts)
        pose.set_fade(fade)
        self._root.append(node)
        try:
            _check_weights(self._context.scene)
        except Exception:
            self._root.remove(node)
            raise
        return pose
