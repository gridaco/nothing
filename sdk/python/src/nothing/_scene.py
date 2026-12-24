"""Build a local drawing and capture its authored NCF as an immutable value."""

from __future__ import annotations

from collections.abc import Sequence
from copy import deepcopy
from dataclasses import dataclass, field
from fractions import Fraction
from functools import partial
from typing import TypeVar
from xml.etree import ElementTree as ET

from ._attachment import _check_id, _on_timeline
from ._batches import _pair_values
from ._geometry import _Container, _check_masks
from ._constraints import _check_constraints
from ._effects import _Filters
from ._mesh import _check_meshes
from ._properties import (
    _Clock, _Fill, _HeldProperty, _Keyable, _Keys, _Numbers, _Track, _U32_MAX, _address,
    _check_fill, _color, _identifier, _integer, _number, _positive_number, _read_span, _resolve, _span, _zoom,
)
from ._skin import _check_skins
from ._source import _positive
from .animation import _Address, _Ease


_T = TypeVar("_T")


@dataclass(slots=True, eq=False)
class _Play:
    _node: ET.Element
    _action: _Action

    @property
    def start(self) -> _Address:
        """Read the current start in its authored unit. An edit can switch units."""
        return _read_span(self._node.attrib["begin"])

    @start.setter
    def start(self, at: _Address) -> None:
        self._node.set("begin", _span("play start", at))

    def retime(
        self, *, start: _Address | None = None, rate: int | Fraction | None = None,
        repeat: int | None = None, fade_in: _Address | None = None,
        fade_out: _Address | None = None, fill: _Fill | None = None,
    ) -> None:
        """Change this play only. Validate the whole transition before writing."""
        attrs = self._node.attrib.copy()
        if start is not None:
            attrs["begin"] = _span("play start", start)
        if rate is not None:
            _positive("play rate", rate)
            attrs["rate"] = str(rate)
        if repeat is not None:
            attrs["repeatCount"] = _integer("play repeat", repeat, 1)
        if fill is not None:
            _check_fill("play", fill)
            attrs["fill"] = fill
        if fade_in is not None:
            attrs["fade-in"] = _span("play fade_in", fade_in)
        if fade_out is not None:
            attrs["fade-out"] = _span("play fade_out", fade_out)
        length = (
            self._action._duration * int(attrs.get("repeatCount", "1"))
            / Fraction(attrs["rate"])
        )
        entry = _resolve(_read_span(attrs.get("fade-in", "0f")), self._action._fps)
        exit = _resolve(_read_span(attrs.get("fade-out", "0f")), self._action._fps)
        if entry + exit > length:
            raise ValueError(f"play fades must fit the scaled playing time of {length}s")
        if attrs["fill"] == "freeze" and exit:
            raise ValueError("a frozen play cannot fade out")
        self._node.attrib.update(attrs)


@dataclass(frozen=True, slots=True, eq=False)
class _Action:
    """One local clock shared by drawing properties on this scene's timeline."""

    _scene: ET.Element
    _node: ET.Element
    _fps: int | Fraction
    _duration: Fraction

    def _target(self, prop: _HeldProperty[_T]) -> None:
        if not isinstance(prop, _HeldProperty) or prop._owner.tag not in {
            "group", "shape", "mesh", "warp", "morph", "ik", "aim", "follow",
        }:
            raise TypeError(
                "use a group property, shape or mesh property, warp points, "
                "morph weight or constraint mix"
            )
        if not _on_timeline(self._scene, prop._owner):
            raise ValueError("the target must belong to the action's scene timeline")

    def linear(
        self, prop: _Keyable[_T], keys: _Keys[_T], *, fill: _Fill = "remove",
        repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Interpolate a drawing property on the action clock.

        Pass a list or tuple of at least two (frame or seconds, value) pairs
        in strictly increasing time order. Each pair is a list or tuple.
        Use fill="freeze" to keep the final value. Keep the track for set_key.
        """
        return self.animate(prop, keys, ease="linear", fill=fill, repeat=repeat, overlap=overlap)

    def animate(
        self, prop: _Keyable[_T], keys: _Keys[_T], *, ease: _Ease | Sequence[_Ease],
        fill: _Fill = "remove", repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Ease a list or tuple of at least two (frame or seconds, value) pairs.

        Each pair is a list or tuple, in strictly increasing local time order.
        Choose "hold", "linear" or Spline for all intervals or give a list
        or tuple with one ease per interval. Keep the track for set_key.
        """
        self._target(prop)
        if not isinstance(prop, _Keyable):
            raise TypeError("this property only accepts action.hold")
        return prop._add(keys, ease, fill, repeat, overlap, action=self)

    def hold(
        self, prop: _HeldProperty[_T], keys: _Keys[_T], *, fill: _Fill = "remove",
        repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Switch a drawing property on the local clock.

        Pass a list or tuple of at least two (frame or seconds, value) pairs
        in strictly increasing time order. Each pair is a list or tuple.
        Keep the returned track for set_key.
        """
        self._target(prop)
        return prop._add(keys, "hold", fill, repeat, overlap, action=self)

    def play(
        self, *, start: _Address, rate: int | Fraction = 1, fill: _Fill = "remove",
        repeat: int | None = None, fade_in: _Address | None = None,
        fade_out: _Address | None = None,
    ) -> _Play:
        """Schedule this action in scene time. Use frames or seconds for start and fades.

        A positive int or Fraction rate scales the action. Fades span all passes.
        Call retime on the returned play to revise just this occurrence.
        """
        _positive("play rate", rate)
        _check_fill("play", fill)
        node = ET.Element("play", rate=str(rate), fill=fill)
        play = _Play(node, self)
        play.start = start
        play.retime(repeat=repeat, fade_in=fade_in, fade_out=fade_out)
        self._node.append(node)
        return play


@dataclass(frozen=True, slots=True, eq=False)
class _Camera(_Filters):
    """A named 2D view. Its tracks run on the scene clock throughout a cut.

    Its filter works on the scene's finished picture while the scene shows
    this camera (provisional). Points and lengths there are viewport units
    from the top left corner, and a zoom leaves them alone.

    center_x — Horizontal coordinate of the camera center in scene units.
    center_y — Vertical coordinate of the camera center in scene units.
    zoom — Positive magnification factor. A value of 1 keeps the original scale.
    roll — Clockwise rotation of the camera in degrees.
    """

    _root: ET.Element
    _timed: _Clock
    center_x: _Keyable[float]
    center_y: _Keyable[float]
    zoom: _Keyable[float]
    roll: _Keyable[float]


class Scene(_Container):
    """A mutable drawing with independent shapes and handles.

    Give both dimensions in scene units, or omit both to inherit the enclosing
    viewport on placement. A standalone render needs a fixed canvas.
    """

    __slots__ = ("_cuts",)

    def __init__(
        self,
        width: float | None = None,
        height: float | None = None,
        *,
        fps: int | Fraction | None = None,
        background: str | None = None,
    ):
        root = ET.Element("scene")
        if width is not None and height is not None:
            root.set("width", _positive_number("width", width))
            root.set("height", _positive_number("height", height))
        elif width is not None or height is not None:
            raise ValueError("supply width and height together or omit both to inherit the viewport")
        if fps is not None:
            _positive("fps", fps)
            if max(fps.numerator, fps.denominator) > _U32_MAX:
                raise ValueError(
                    "scene fps numerator and denominator must fit in 32 bits"
                )
            root.set("frame-rate", str(fps))
        if background is not None:
            root.set("background", _color(background))
        super().__init__(root, fps)
        self._cuts: ET.Element | None = None

    @property
    def background(self) -> _Keyable[str]:
        """Key the viewport color. The omitted base is transparent black."""
        return _Keyable(self._root, self._timed, "background", _color)

    def action(self, name: str, *, duration: _Address) -> _Action:
        """Declare a gesture in local frames or exact seconds (experimental).

        Bind properties with action.linear, action.hold or action.animate. Schedule
        at least one action.play(start=...) before freezing the drawing.
        """
        if not self._timed:
            raise ValueError("an action requires a scene fps")
        _identifier("action", name)
        if self._root.find(f"action[@id='{name}']") is not None:
            raise ValueError(f"duplicate action name {name!r}")
        span = _span("action duration", duration, positive=True)
        node = ET.SubElement(self._root, "action", id=name, dur=span)
        return _Action(self._root, node, self._timed, _resolve(duration, self._timed))

    def camera(
        self,
        name: str,
        *,
        center: tuple[float | None, float | None] | _Numbers | list[float | None] | None = None,
        zoom: float = 1,
        roll: float = 0,
    ) -> _Camera:
        """Declare a 2D camera (experimental). The first is the initial view.

        Omit center or use None on either axis to follow the viewport center
        on that axis, e.g. center=(20, None). Positive roll turns the camera
        clockwise in degrees. Animate center_x, center_y, zoom or roll with
        linear or hold. Use the returned handle with scene.cut.
        """
        _check_id(self._root, name)
        position = {}
        if center is not None:
            pair = _pair_values("center-x and center-y", center)
            for axis, value in zip(("center-x", "center-y"), pair):
                if value is not None:
                    position[axis] = _number(axis, value)
        node = ET.Element(
            "camera", {"id": name, **position}, zoom=_zoom(zoom), roll=_number("roll", roll)
        )
        self._root.attrib.setdefault("camera", name)
        self._root.append(node)
        return _Camera(
            node, self._timed,
            _Keyable(node, self._timed, "center-x", partial(_number, "center-x")),
            _Keyable(node, self._timed, "center-y", partial(_number, "center-y")),
            _Keyable(node, self._timed, "zoom", _zoom),
            _Keyable(node, self._timed, "roll", partial(_number, "roll")),
        )

    def _camera_id(self, view: _Camera) -> str:
        if type(view) is not _Camera:
            raise TypeError("use a camera handle")
        if view._root not in self._root:
            raise ValueError("camera must belong to this scene")
        return view._root.attrib["id"]

    @property
    def view(self) -> _HeldProperty[_Camera]:
        """Select camera handles with held keys. Use repeat to replay a set of cuts."""
        return _HeldProperty(self._root, self._timed, "camera", self._camera_id)

    def cut(self, *, to: _Camera, at: _Address) -> None:
        """Select a camera from this scene starting at a frame or exact seconds.

        Supply fps on the scene. Add cuts in strictly increasing order after
        frame zero. The last view stays selected. All tracks keep scene time.
        """
        target = self._camera_id(to)
        if not self._timed:
            raise ValueError("a camera cut requires a scene fps")
        label, address = _address(at)
        instant = _resolve(at, self._timed)
        if not instant:
            raise ValueError("a cut must follow frame zero")
        track = self._cuts
        if track is None:
            if self.view._track() is not None:
                raise ValueError("camera already has a view track. Edit that track or use view.hold.")
            track = ET.SubElement(self._root, "animate", attributeName="camera", fill="freeze")
            ET.SubElement(track, "key", frame="0", value=self._root.attrib["camera"])
            self._cuts = track
        else:
            previous = track[-1].attrib
            last = previous.get("time") or previous["frame"] + "f"
            if instant <= _resolve(_read_span(last), self._timed):
                raise ValueError(f"cut times must be strictly increasing after {last}")
        track[-1].set("ease", "hold")
        ET.SubElement(track, "key", {label: address, "value": target})

    def freeze(self) -> Drawing:
        """Capture the current revision without sealing the working drawing."""
        return Drawing(self)


def _serialize(root: ET.Element) -> bytes:
    """Validate and capture a revision, keeping mixed text whitespace intact."""
    _check_meshes(root)
    _check_masks(root)
    _check_constraints(root)
    _check_skins(root)
    for placement in root.iter("sequence"):
        if "href" not in placement.attrib and not any(
            child.tag in {"group", "shape", "mesh", "warp", "sequence"} for child in placement
        ):
            raise ValueError("an inline sequence needs drawable content")
    for action in root.iterfind("action"):
        if not len(action):
            raise ValueError(f"action {action.attrib['id']!r} needs at least one play")
    for region in root.iter("boolean"):
        if len(region.findall("shape")) < 2:
            raise ValueError(f"boolean {region.attrib['type']} needs at least two operands")
    root = deepcopy(root)
    # Treat mixed content as a leaf during indentation. Whitespace beside
    # a span, its fill or a text track would become literal copy.
    lines = [(line, list(line)) for line in root.iter("text") if len(line)]
    for line, _ in lines:
        del line[:]
    ET.indent(root)
    for line, children in lines:
        line.extend(children)
    # XML normalizes literal carriage returns even inside mixed text.
    payload: bytes = ET.tostring(root, encoding="utf-8")
    return payload.replace(b"\r", b"&#13;") + b"\n"


@dataclass(frozen=True, slots=True)
class Drawing:
    """An immutable revision from scene.freeze(). Start and edit with Scene.

    Referenced image and brush files stay external.
    """

    _payload: bytes = field(repr=False)

    def __init__(self, scene: Scene):
        if type(scene) is not Scene:
            raise TypeError("expected a Scene to freeze")
        object.__setattr__(self, "_payload", _serialize(scene._root))

    def ncf(self) -> bytes:
        """Return the captured UTF-8 NCF document."""
        return self._payload
