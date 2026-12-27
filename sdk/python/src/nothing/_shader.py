"""An author's own shader. The drawing links its WGSL file and gives its controls their values."""

from __future__ import annotations

from collections.abc import Iterator
from functools import partial
from xml.etree import ElementTree as ET

from ._batches import _item
from ._brush import _href
from ._properties import _Clock, _Keyable, _color, _number

_Value = float | str

# The keywords and reserved words of WGSL. The readers of NCF refuse the same ones.
_RESERVED = frozenset("""
    alias break case const const_assert continue continuing default diagnostic discard else enable
    false fn for if let loop override requires return struct switch true var while NULL Self abstract
    active alignas alignof as asm asm_fragment async attribute auto await become cast catch class
    co_await co_return co_yield coherent column_major common compile compile_fragment concept
    const_cast consteval constexpr constinit crate debugger decltype delete demote demote_to_helper do
    dynamic_cast enum explicit export extends extern external fallthrough filter final finally friend
    from fxgroup get goto groupshared highp impl implements import inline instanceof interface layout
    lowp macro macro_rules match mediump meta mod module move mut mutable namespace new nil noexcept
    noinline nointerpolation non_coherent noncoherent noperspective null nullptr of operator package
    packoffset partition pass patch pixelfragment precise precision premerge priv protected pub public
    readonly ref regardless register reinterpret_cast require resource restrict self set shared sizeof
    smooth snorm static static_assert static_cast std subroutine super target template this thread_local
    throw trait try type typedef typeid typename typeof union unless unorm unsafe unsized use using
    varying virtual volatile wgsl where with writeonly yield
""".split())


def _name(name: str) -> str:
    """A control is an input of a WGSL function, so its name has to be one there."""
    refusal = f"{name!r} cannot name a control"
    if name == "_" or not name.isidentifier():
        raise ValueError(f"{refusal}. Begin with a letter and go on with letters, digits and underscores")
    if name.startswith("__") or name in _RESERVED:
        raise ValueError(f"{refusal}, because WGSL reserves it")
    if name.startswith("nothing_"):
        raise ValueError(f"{refusal}. Names that begin with nothing_ are the engine's")
    if name in ("p", "color", "source", "bounds"):
        raise ValueError(f"{refusal}. A shader finds the point, the color there, the picture and its box "
                         "under p, color, source and bounds")
    return name


def _value(name: str, value: _Value) -> str:
    if isinstance(value, str):
        with _item(name):
            return _color(value)
    if type(value) not in (int, float):
        raise TypeError(f"{name} must be a number or a color")
    return _number(name, value)


def _key(name: str, color: bool, value: _Value) -> str:
    """Every key gives the kind of value that the control started with."""
    encoded = _value(name, value)
    if encoded.startswith("#") != color:
        raise TypeError(f"{name} holds {'a color' if color else 'a number'}, so each key needs one too")
    return encoded


class _Control(_Keyable[_Value]):
    """One control of a shader. Its keys are numbers or colors, like its first value."""

    __slots__ = ()

    @property
    def _label(self) -> str:
        return self._owner.attrib["name"]


class _Shader:
    """One use of a shader. Read a control by its name and key it like any property.

    Brackets reach every control, including a name that Python keeps for
    itself: pencil["lambda"] is the same kind of property as pencil.amount.
    A loop over the handle goes through the names.
    """

    _root: ET.Element
    _timed: _Clock

    def __init__(self, root: ET.Element, timed: _Clock) -> None:
        vars(self).update(_root=root, _timed=timed)

    def __setattr__(self, name: str, value: object) -> None:
        raise AttributeError(f"cannot assign to {name!r}. Key a control with linear or hold")

    def __iter__(self) -> Iterator[str]:
        return (node.attrib["name"] for node in self._root)

    def __getitem__(self, name: str) -> _Control:
        for node in self._root:
            if node.get("name") == name:
                color = node.attrib["value"].startswith("#")
                return _Control(node, self._timed, "value", partial(_key, name, color))
        names = ", ".join(self)
        raise KeyError(f"no control {name!r} was given to {self._root.attrib['href']}. "
                       + (f"It has {names}" if names else "It has none"))

    def __getattr__(self, name: str) -> _Control:
        # Python asks for its own names too, even on a handle that is still being made.
        if name.startswith("__") or name in ("_root", "_timed"):
            raise AttributeError(name)
        try:
            return self[name]
        except KeyError as error:
            raise AttributeError(error.args[0]) from None


def _shader(href: str, controls: dict[str, _Value]) -> ET.Element:
    path = _href(href)
    stem = path[:-len(".wgsl")]
    if ":" in path or not path.lower().endswith(".wgsl") or not stem or stem.endswith("/"):
        raise ValueError("a shader needs the relative path of a .wgsl file")
    node = ET.Element("shader", href=path)
    for name, value in controls.items():
        ET.SubElement(node, "param", name=_name(name), value=_value(name, value))
    return node
