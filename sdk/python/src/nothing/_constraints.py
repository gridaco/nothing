"""Author group constraints and spring inputs. Sampling belongs to the reader."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass
from functools import partial
from math import tau
from typing import get_args
from xml.etree import ElementTree as ET

from . import _geometry, _morph
from ._attachment import _Insertion, _group_id, _lineage
from ._batches import _batch, _item
from ._choices import FollowAxis, IkBend
from ._properties import (
    _Clock, _Keyable, _Numbers, _Point, _choice, _number, _pair, _resolve, _span, _unit,
)
from .animation import _Address, _Seconds

_mix = partial(_unit, "mix")
_Links = float | tuple[float, ...] | _Numbers


@dataclass(frozen=True, slots=True, eq=False)
class _Constraint:
    _node: ET.Element
    _timed: _Clock

    @property
    def mix(self) -> _Keyable[float]:
        """Key the share of the turn or displacement, from 0 to 1."""
        return _Keyable(self._node, self._timed, "mix", _mix)

    def set_mix(self, value: float) -> None:
        """Revise the base share without changing the keys."""
        self._node.set("mix", _mix(value))


@dataclass(frozen=True, slots=True)
class _SpringInput:
    _morph: _morph._Morph
    _x: float
    _y: float
    _angle: float

    def __post_init__(self) -> None:
        _number("x", self._x)
        _number("y", self._y)
        _number("angle", self._angle)


def _spring(
    count: int, frequency: _Links, damping: _Links, reach: _Links, scale: _Links,
    resets: Sequence[_Address] | None, fps: _Clock,
) -> ET.Element:
    node = ET.Element("spring")

    def values(name: str, value: _Links) -> Sequence[float]:
        if isinstance(value, (tuple, list)):
            entries = _batch(name, value, form="numbers")
        elif isinstance(value, (int, float)):
            entries = (value,)
        else:
            raise TypeError(f"spring {name} needs a number or a list or tuple of numbers")
        if len(entries) not in (1, count):
            raise ValueError(f"spring {name} needs one value or one per link ({count})")
        encoded = []
        for i, entry in enumerate(entries):
            field = f"{name}[{i}]" if isinstance(value, (tuple, list)) else name
            encoded.append(_number(field, entry))
            if name != "scale" and entry <= 0:
                raise ValueError(f"spring {field} must be positive")
        node.set(name, " ".join(encoded))
        return entries if len(entries) == count else (entries[0],) * count

    frequencies = values("frequency", frequency)
    ratios = values("damping", damping)
    values("reach", reach)
    values("scale", scale)
    for i, (hz, ratio) in enumerate(zip(frequencies, ratios)):
        q = tau * hz / 240
        if q >= 1:
            raise ValueError(f"spring frequency too high at link {i}, use less than 120/π Hz")
        if q * q + 4 * (ratio * q) >= 4:
            raise ValueError(f"unstable spring at link {i}. Lower frequency or damping")
    if resets is not None:
        times = _batch("resets", resets, form="frames or seconds(...)")
        if not times:
            raise ValueError("supply at least one reset or omit resets")
        encoded = []
        previous = None
        for i, t in enumerate(times):
            field = f"resets[{i}]"
            encoded.append(_span(field, t))
            if fps is None and not isinstance(t, _Seconds):
                raise ValueError(f"{field} in frames requires a scene fps or use seconds(...)")
            instant = _resolve(t, fps or 1)
            if previous is not None and instant <= previous:
                raise ValueError(f"{field} at {instant}s must be later than resets[{i - 1}] at {previous}s")
            previous = instant
        node.set("resets", " ".join(encoded))
    return node


def _read_groups(scene: ET.Element) -> set[ET.Element]:
    """A corrective cannot change these transforms after the rig reads them."""
    names: set[str] = set()
    for node in scene.iter():
        if node.tag in ("spring", "ik"):
            names.update(node.get("bones", "").split())
            if node.tag == "ik":
                names.add(node.attrib["target"])
        elif node.tag == "drive" and "from" in node.attrib:
            names.update((node.attrib["from"], node.attrib["to"]))
    if not names:
        return set()
    parents = {child: parent for parent in scene.iter() for child in parent}
    groups: set[ET.Element] = set()
    for group in scene.iter("group"):
        if group.get("id") in names:
            groups.add(group)
            groups.update(node for node in _lineage(parents, group) if node.tag == "group")
    return groups


def _fixed(group: ET.Element, field: str) -> float | None:
    # A nonzero weight can change the base. Leave those lengths to the reader.
    if group.find(f"morph-target[@{field}]") is not None:
        return None
    return float(group.get(field, "1" if field.startswith("scale-") else "0"))


def _check_lengths(
    ik: ET.Element, upper: ET.Element, lower: ET.Element, parents: tuple[ET.Element, ...],
) -> None:
    """Zero lengths can be tested before rotation, without solving any angles."""
    for parent in parents:
        if 0 in (_fixed(parent, "scale-x"), _fixed(parent, "scale-y")):
            raise ValueError("the IK parent transform is singular at the base")
    sx, sy = _fixed(upper, "scale-x"), _fixed(upper, "scale-y")
    if (sx is not None and sy is not None and sx != sy) or _fixed(upper, "skew-x") not in (0, None):
        raise ValueError("the first IK bone must scale uniformly without skew")
    first_zero = second_zero = True
    for axis in ("x", "y"):
        start = _fixed(upper, f"pivot-{axis}")
        joint = _fixed(lower, f"pivot-{axis}")
        shift = _fixed(lower, f"translate-{axis}")
        if joint is None or shift is None or start != joint + shift:
            first_zero = False
        if joint != float(ik.attrib[f"tip-{axis}"]) and _fixed(lower, f"scale-{axis}") != 0:
            second_zero = False
    if first_zero or sx == sy == 0:
        raise ValueError("the first IK bone has zero length at the base")
    if second_zero:
        raise ValueError("the second IK bone has zero length at the base")


def _check_constraints(scene: ET.Element) -> None:
    """Check structural dependencies in document order, including reversed edits."""
    if not any(n.tag in ("aim", "follow", "ik", "spring", "drive") for n in scene.iter()):
        return
    readers = _read_groups(scene)
    for group in readers:
        if {"u", "v", "along", "vertex"}.intersection(group.attrib):
            raise ValueError("IK, a spring or an angle drive cannot read a group placed by a locator")

    groups = {g.attrib["id"]: g for g in scene.iter("group") if "id" in g.attrib}
    parents = {child: parent for parent in scene.iter() for child in parent}
    writers: set[str] = set()
    previous_reads: set[ET.Element] = set()
    for node in scene.iter():
        if node.tag not in ("ik", "spring") or "bones" not in node.attrib:
            continue
        names = node.attrib["bones"].split()
        for name in names:
            if name in writers:
                raise ValueError(f"bone {name!r} already belongs to an IK chain or spring")
            writers.add(name)
        if node.tag == "ik":
            upper, lower = (groups[name] for name in names)
            target = groups[node.attrib["target"]]
            if upper in previous_reads or lower in previous_reads:
                raise ValueError("an earlier IK chain reads a bone of a later chain")
            target_path = (target, *_lineage(parents, target))
            if upper in target_path:
                raise ValueError("the IK target lies inside its own chain")
            ancestors = _lineage(parents, upper)
            _check_lengths(node, upper, lower, ancestors)
            previous_reads.update((lower, upper, *ancestors, *target_path))

    helpers = {parents[node]: node for node in scene.iter() if node.tag in ("aim", "follow")}
    if readers.intersection(helpers):
        raise ValueError("aim or follow cannot move a group read by IK, a spring or a drive")
    for group, constraint in helpers.items():
        target = groups[constraint.attrib["target"]]
        path = (*_lineage(parents, group), target, *_lineage(parents, target))
        if any(part in helpers for part in path):
            raise ValueError("aim or follow cannot depend on a group receiving aim or follow")
        for part in (group, *path):
            if {"u", "v", "along", "vertex"}.intersection(part.attrib):
                raise ValueError("aim and follow require groups without locators")


class _Chains(_Insertion):
    """Chains live beside their first bone, on the same timeline."""

    __slots__ = ()

    def _chain(self, bones: tuple[_geometry._Group, ...]) -> str:
        if not bones:
            raise ValueError("supply at least one bone")
        names: list[str] = []
        parent = self._root
        for i, bone in enumerate(bones):
            with _item(f"bones[{i}]"):
                name = _group_id(self._context, bone)
                if bone._root not in parent:
                    raise ValueError(f"bone {name!r} must be a direct child of its chain parent")
            names.append(name)
            parent = bone._root
        return " ".join(names)

    def _add_chain(self, node: ET.Element) -> None:
        # IK must precede any dependent chain inside a bone. Preserve call
        # order among chains under this owner, and every drawing slot.
        if node.tag == "ik":
            self._root.insert(len(self._root.findall("ik")), node)
        else:
            self._root.append(node)
        try:
            _check_constraints(self._context.scene)
            _morph._check_correctives(self._context.scene)
        except Exception:
            self._root.remove(node)
            raise

    def ik(
        self, bones: Sequence[_geometry._Group], *, tip: _Point, target: _geometry._Group, bend: IkBend,
        mix: float = 1,
    ) -> _Constraint:
        """Turn two nested groups to reach a pivot.

        Pass a list or tuple of two named group handles, parent first.
        Set tip to an (x, y) list or tuple in the second group's space.
        """
        chain = _batch("bones", bones, form="named group handles")
        if len(chain) != 2:
            raise ValueError("IK needs exactly two bones")
        node = ET.Element("ik", {
            "bones": self._chain(chain),
            **_pair(("tip-x", "tip-y"), tip),
            "target": _group_id(self._context, target),
            "bend": _choice("IK bend", bend, get_args(IkBend)),
            "mix": _mix(mix),
        })
        self._add_chain(node)
        return _Constraint(node, self._timed)

    def spring(
        self, bones: Sequence[_geometry._Group], *, frequency: _Links, damping: _Links,
        reach: _Links, scale: _Links = 1, resets: Sequence[_Address] | None = None,
    ) -> None:
        """Swing a nonempty list or tuple of nested named groups, parent first.

        Give frequency in Hz, damping ratio, reach in root units and scale.
        For each, pass a number or a list or tuple with one value or one
        per link. For resets use a nonempty list or tuple of increasing
        frames or seconds(...).
        """
        chain = _batch("bones", bones, form="named group handles")
        names = self._chain(chain)
        node = _spring(len(chain), frequency, damping, reach, scale, resets, self._timed)
        node.set("bones", names)
        self._add_chain(node)


class _GroupConstraints(_Insertion):
    __slots__ = ()

    @property
    def name(self) -> str | None:
        """This group's static scene ID, if given at creation."""
        return self._root.get("id")

    def _helper(self, node: ET.Element, target: _geometry._Group) -> _Constraint:
        if self._root.find("aim") is not None or self._root.find("follow") is not None:
            raise ValueError("a group may receive only one aim or follow")
        node.set("target", _group_id(self._context, target))
        if self._context.host is not self._context.scene:
            raise ValueError("aim and follow require a receiver outside shapes")
        if self._context.in_warp or target._context.in_warp:
            raise ValueError("aim and follow require groups outside warps")
        self._root.append(node)
        try:
            _check_constraints(self._context.scene)
        except Exception:
            self._root.remove(node)
            raise
        return _Constraint(node, self._timed)

    def aim(self, target: _geometry._Group, *, mix: float = 1) -> _Constraint:
        """Turn the positive x axis toward a named group's pivot."""
        return self._helper(ET.Element("aim", mix=_mix(mix)), target)

    def follow(
        self, target: _geometry._Group, *, axis: FollowAxis = "xy", mix: float = 1,
    ) -> _Constraint:
        """Follow the target pivot along the chosen timeline axes."""
        axes = _choice("follow axis", axis, get_args(FollowAxis))
        return self._helper(ET.Element("follow", axis=axes, mix=_mix(mix)), target)

    def morph_spring(
        self, morphs: Sequence[_morph._Morph], *, inputs: Sequence[_SpringInput], frequency: _Links,
        damping: _Links, reach: _Links, scale: _Links = 1,
        resets: Sequence[_Address] | None = None,
    ) -> None:
        """Write one morph weight per swinging link from keyed inputs on this clock.

        Pass nonempty lists or tuples of output morphs and morph.input(...)
        values. For each spring setting pass a number or a list or tuple with
        one value or one per link. Use a nonempty list or tuple of increasing
        frames or seconds(...) for resets.
        """
        outputs = _batch("morphs", morphs, form="output morph handles")
        sources = _batch("inputs", inputs, form="morph.input(...) values")
        if not outputs:
            raise ValueError("a morph spring needs one or more output morphs")
        if not sources:
            raise ValueError("a morph spring needs one or more inputs")
        names: dict[str, None] = {}
        for i, morph in enumerate(outputs):
            with _item(f"morphs[{i}]"):
                name = _morph._reach(morph, self._root)
                if name in names:
                    raise ValueError(f"a spring cannot list output morph {name!r} twice")
                names[name] = None
        node = _spring(len(names), frequency, damping, reach, scale, resets, self._timed)
        node.set("morphs", " ".join(names))
        for i, source in enumerate(sources):
            with _item(f"inputs[{i}]"):
                if not isinstance(source, _SpringInput):
                    raise TypeError("supply a spring input such as turn.input(x=64)")
                ET.SubElement(node, "input", morph=_morph._reach(source._morph, self._root),
                              x=str(source._x), y=str(source._y), angle=str(source._angle))
        self._root.append(node)
        try:
            _morph._check_weights(self._context.scene)
        except Exception:
            self._root.remove(node)
            raise
