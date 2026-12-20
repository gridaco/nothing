"""Read the declared inputs of one drawing without resolving its references."""

import re
from collections.abc import Mapping
from dataclasses import dataclass
from fractions import Fraction
from math import isfinite
from os import PathLike
from pathlib import Path
from types import MappingProxyType
from typing import Never
from xml.etree import ElementTree as ET

from ._properties import _identifier
from ._scene import Drawing


@dataclass(frozen=True, slots=True)
class _Parameter:
    """Base is the clamped rest weight, independent of keys and host inputs.

    name — Morph identifier to use when directing an individual placement.
    min — Inclusive lower weight bound.
    max — Inclusive upper weight bound.
    base — Rest weight in the declared range, before animation or overrides.
    keyed — Whether the source declares a weight animation for this morph.
    """

    name: str
    min: float
    max: float
    base: float
    keyed: bool


@dataclass(frozen=True, slots=True)
class _Controls:
    """Declarations on the inspected drawing only.

    fps — Exact source frame rate, or None if the drawing omits it.
    parameters — Read-only mapping from names to controllable, bounded morphs.
    actions — Declared action names for placement delays.
    """

    fps: Fraction | None
    parameters: Mapping[str, _Parameter]
    actions: tuple[str, ...]


class _SceneBuilder(ET.TreeBuilder):
    # Reject declarations before entity expansion. Comments and XML declarations are fine.
    def doctype(self, name: str, pubid: str | None, system: str | None) -> Never:
        raise ValueError("NCF does not allow a document type declaration")

    def pi(self, target: str, text: str | None = None) -> Never:
        raise ValueError("NCF does not allow processing instructions")


def _scalar(node: ET.Element, key: str) -> float:
    raw = node.get(key, "")
    # Python float also accepts digit separators, whitespace and non-ASCII digits.
    if re.fullmatch(r"[+\-0-9.eE]+", raw):
        try:
            value = float(raw)
        except ValueError:
            pass
        else:
            if isfinite(value):
                return value
    raise ValueError(f"morph {node.get('id')!r} needs a finite {key}")


def _declarations(scene: ET.Element) -> _Controls:
    if scene.tag != "scene":
        raise ValueError("expected an NCF scene")
    fps = None
    rate = scene.get("frame-rate")
    if rate is not None:
        if not re.fullmatch(r"\+?[0-9]+(?:/\+?[0-9]+)?", rate):
            raise ValueError("expected a positive integer or ratio for frame-rate")
        numerator, _, denominator = rate.partition("/")
        if not int(numerator) or (denominator and not int(denominator)):
            raise ValueError("frame-rate must be positive")
        fps = Fraction(int(numerator), int(denominator or 1))

    actions = tuple(node.get("id", "") for node in scene.findall("action"))
    for name in actions:
        _identifier("action", name)
    if actions and fps is None:
        raise ValueError("actions require a scene frame-rate")
    if len(actions) != len(set(actions)):
        raise ValueError("duplicate action name")

    # A spring can occur after its outputs. Bounds there only clamp the result.
    written = {name for spring in scene.iter("spring")
               for name in spring.get("morphs", "").split()}
    parameters = {}
    seen = set()
    for morph in scene.iterfind(".//group/morph"):
        name = morph.get("id", "")
        _identifier("morph", name)
        if name in seen:
            raise ValueError(f"duplicate morph {name!r}")
        seen.add(name)
        if "min" not in morph.attrib and "max" not in morph.attrib:
            continue
        low, high = _scalar(morph, "min"), _scalar(morph, "max")
        if low >= high:
            raise ValueError(f"morph {name!r} needs min less than max")
        if morph.find("drive") is not None or morph.find("combine") is not None:
            raise ValueError(f"driven or combined morph {name!r} cannot declare bounds")
        if name in written:
            continue
        base = min(high, max(low, 0.0))
        if "weight" in morph.attrib:
            base = _scalar(morph, "weight")
            if not low <= base <= high:
                raise ValueError(f"morph {name!r} weight outside [{low}, {high}]")
        parameters[name] = _Parameter(name, low, high, base, morph.find("animate") is not None)
    return _Controls(fps, MappingProxyType(parameters), actions)


def controls(source: Drawing | str | PathLike[str]) -> _Controls:
    """List the controls of a frozen Drawing or saved .nothing file (experimental).

    Read .parameters[name] for name, min, max, base and keyed. Read .actions
    for names accepted by delay, and .fps for the source clock if declared.
    The result is an immutable snapshot. No links are followed or frames
    evaluated. Use nothing check on the final edit for full validation.
    """
    if isinstance(source, Drawing):
        return _declarations(ET.fromstring(source.ncf()))
    if not isinstance(source, (str, PathLike)):
        raise TypeError("pass a .nothing path or a frozen Drawing from scene.freeze()")
    path = Path(source)
    try:
        root = ET.fromstring(path.read_text(encoding="utf-8"),
                             parser=ET.XMLParser(target=_SceneBuilder()))
        return _declarations(root)
    except (ET.ParseError, ValueError) as error:
        raise ValueError(f"{path}: {error}") from error
