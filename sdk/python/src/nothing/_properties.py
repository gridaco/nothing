"""Private NCF value encoders and atomic, time-addressed property edits."""

from __future__ import annotations

import re
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from fractions import Fraction
from functools import partial
from typing import TYPE_CHECKING, Generic, TypeVar, cast, get_args, overload
from xml.etree import ElementTree as ET

# Resolve morph annotations through the package after geometry imports finish.
import nothing

from ._batches import _batch, _item, _pair_values
from ._choices import Facing, KeyEase, TrackFill
from .animation import Spline, _Address, _Ease, _Seconds, seconds

if TYPE_CHECKING:
    import nothing._morph
    from ._scene import _Action

_U32_MAX = 2**32 - 1
_F32_MAX = float.fromhex("0x1.fffffep127")
_COLORS = {"white": "#FFFFFFFF", "red": "#FF0000FF"}
# Preserve fixed tuple arities while accepting prebound lists of integer units.
_Numbers = list[float] | list[int]
_Point = tuple[float, float] | _Numbers
_Points = Sequence[_Point]
_Orient = Facing
_Fill = TrackFill
_T = TypeVar("_T")
_Clock = int | Fraction | None
_Key = tuple[_Address, _T] | list[int | _T] | list[_Address | _T]
_Keys = Sequence[_Key[_T]]


def _identifier(kind: str, name: str) -> None:
    if type(name) is not str:
        raise TypeError(f"{kind} name must be a string")
    if not re.fullmatch(r"[A-Za-z0-9_-]+", name):
        raise ValueError(f"{kind} name must match [A-Za-z0-9_-]+")


def _check_fill(kind: str, fill: _Fill) -> None:
    _choice(f"{kind} fill", fill, get_args(_Fill))


def _color(value: str) -> str:
    if type(value) is not str:
        raise TypeError("color must be a string")
    if value in _COLORS:
        return _COLORS[value]
    if not re.fullmatch(r"#[0-9a-fA-F]{8}", value):
        raise ValueError("expected #RRGGBBAA, white or red")
    return value


def _integer(name: str, value: int, minimum: int = 0) -> str:
    if type(value) is not int:
        raise TypeError(f"{name} must be an integer")
    if not minimum <= value <= _U32_MAX:
        raise ValueError(f"{name} must be in [{minimum}, {_U32_MAX}]")
    return str(value)


def _number(name: str, value: float, *, length: bool = False) -> str:
    if type(value) not in (int, float):
        raise TypeError(f"{name} must be an int or float")
    if not abs(value) <= _F32_MAX:
        raise ValueError(f"{name} must be finite and within single-precision range")
    if length and value < 0:
        raise ValueError(f"{name} cannot be negative")
    return str(value)


def _choice(name: str, value: str, options: tuple[str, ...]) -> str:
    if type(value) is not str or value not in options:
        raise ValueError(f"{name} must be one of {', '.join(options)}")
    return value


def _unit(name: str, value: float) -> str:
    encoded = _number(name, value)
    if not 0 <= value <= 1:
        raise ValueError(f"{name} must be in [0, 1]")
    return encoded


_opacity = partial(_unit, "opacity")


def _positive_number(name: str, value: float) -> str:
    encoded = _number(name, value)
    # Half the smallest positive binary32 subnormal rounds to zero.
    if value <= 2**-150:
        raise ValueError(f"{name} must stay positive at single precision")
    return encoded


_zoom = partial(_positive_number, "zoom")
_size = partial(_positive_number, "size")


def _line(name: str, value: str) -> str:
    if type(value) is not str:
        raise TypeError(f"{name} must be a string")
    # XML 1.0 character data on a single line. Keep tabs and all literal spaces.
    if re.search(
        r"[\x00-\x08\x0a-\x1f\x85\u2028\u2029\ud800-\udfff\ufffe\uffff]", value
    ):
        raise ValueError(f"{name} must be valid XML text on one line")
    return value


def _pair(names: tuple[str, str], values: _Point) -> dict[str, str]:
    pair = _pair_values(f"{names[0]} and {names[1]}", values)
    return {name: _number(name, v) for name, v in zip(names, pair)}


def _progress(name: str, closed: bool, value: float) -> str:
    encoded = _number(name, value)
    if not closed and not 0 <= value <= 1:
        raise ValueError(f"{name} must be in [0, 1] on an open contour")
    return encoded


def _orient(value: _Orient) -> str:
    return _choice("orient", value, get_args(_Orient))


def _span(name: str, value: _Address, *, positive: bool = False) -> str:
    if isinstance(value, _Seconds):
        if positive and not value.value:
            raise ValueError(f"{name} must be positive")
        return str(value)
    return _integer(f"{name} in frames (or use seconds)", value, int(positive)) + "f"


def _resolve(value: _Address, fps: int | Fraction) -> Fraction:
    return value.value if isinstance(value, _Seconds) else Fraction(value, fps)


def _read_span(span: str) -> _Address:
    return int(span[:-1]) if span.endswith("f") else seconds(Fraction(span[:-1]))


def _source_time(
    at: _Address, fps: int | Fraction, start: _Address, duration: _Address, source_start: _Address,
) -> _Seconds:
    """Resolve one active unit-speed placement. Keep offsets exact between clocks."""
    _span("parent time", at)
    t, begin = _resolve(at, fps), _resolve(start, fps)
    stop = begin + _resolve(duration, fps)
    if not begin <= t < stop:
        raise ValueError(f"parent time {t}s is outside the placement [{begin}s, {stop}s)")
    return seconds(t - begin + _resolve(source_start, fps))


def _address(at: _Address) -> tuple[str, str]:
    if isinstance(at, _Seconds):
        return "time", str(at)
    return "frame", _integer("frame (or use seconds)", at)


def _address_hint(track: ET.Element, at: _Address, fps: int | Fraction) -> str:
    """After a miss, identify only an existing key at exactly the same instant."""
    if isinstance(at, _Seconds):
        frame = at.value * fps
        if frame.denominator != 1 or frame > _U32_MAX:
            return ""
        label, address = "frame", str(frame)
        argument = f"frame={address}"
    else:
        cue = _resolve(at, fps)
        label, address = "time", f"{cue}s"
        args = str(cue.numerator)
        if cue.denominator != 1:
            args += f", {cue.denominator}"
        argument = f"at=seconds({args})"
    if any(key.get(label) == address for key in track):
        if label == "time":
            return f". Run `from nothing.animation import seconds`, then use {argument} in set_key."
        return f". This track has a key at that instant. Use {argument} in set_key."
    return ""


def _outgoing(key: ET.Element, ease: _Ease) -> None:
    if isinstance(ease, Spline):
        key.set("ease", "spline")
        key.set("keySplines", f"{ease.x1} {ease.y1} {ease.x2} {ease.y2}")
    else:
        if type(ease) is not str:
            raise TypeError('use "hold", "linear" or Spline(x1, y1, x2, y2)')
        name = _choice("ease", ease, get_args(KeyEase))
        if name == "spline":
            raise ValueError("use Spline(x1, y1, x2, y2) for spline easing")
        key.set("ease", name)


@dataclass(frozen=True, slots=True, eq=False)
class _Track(Generic[_T]):
    """One contribution. Add other tracks through the property or action."""

    _prop: _HeldProperty[_T]
    _node: ET.Element

    @overload
    def set_key(self, *, frame: int, value: _T) -> None: ...

    @overload
    def set_key(self, *, at: _Address, value: _T) -> None: ...

    def set_key(
        self, *, value: _T, frame: int | None = None, at: _Address | None = None,
    ) -> None:
        """Replace one existing value at its original frame= or at=seconds(...) address.

        Keep the track returned by linear or hold. T is the property's value
        type. Both frame=6 and at=6 select a frame key. For a time key, pass
        the Seconds value returned by seconds(...) even when the key falls
        on a whole frame. An unknown address leaves the track intact.

            from nothing.animation import seconds
            track.set_key(at=seconds(1, 2), value=new_value)
        """
        self._prop._set_key(self._node, frame, at, value)


@dataclass(frozen=True, slots=True, eq=False)
class _HeldProperty(Generic[_T]):
    """Switch values on integer frames or exact seconds. Keep the returned track to edit."""

    _owner: ET.Element
    _timed: _Clock
    _name: str
    _encode: Callable[[_T], str]

    @property
    def _label(self) -> str:
        """What messages call this property. A shader's control goes by its own name."""
        return self._name

    def hold(
        self, keys: _Keys[_T], *, fill: _Fill = "remove",
        repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Hold each value until the next key.

        Pass a list or tuple of at least two (frame or seconds, value) pairs
        in strictly increasing time order. Each pair is a list or tuple.
        Use fill="freeze" to keep the final value. Keep the track for set_key.
        """
        return self._add(keys, "hold", fill, repeat, overlap)

    def _track(self) -> ET.Element | None:
        return self._owner.find(f"animate[@attributeName='{self._name}']")

    def _encode_key(self, at: _Address, value: _T) -> str:
        try:
            return self._encode(value)
        except (TypeError, ValueError) as error:
            label, address = _address(at)
            where = f"{self._owner.tag}.{self._label} key at {label} {address}"
            raise type(error)(f"{where}: {error}") from error

    def _check_interval(self, left: str, right: str) -> None:
        """Structured values can constrain which endpoints interpolate."""

    def _add(
        self, keys: _Keys[_T], ease: _Ease | Sequence[_Ease], fill: _Fill,
        repeat: int | None, overlap: bool, *, action: _Action | None = None,
    ) -> _Track[_T]:
        if self._timed is None:
            raise ValueError(f"a {self._label} track requires a scene fps")
        if type(overlap) is not bool:
            raise TypeError("overlap must be a bool")
        if self._owner.find(f"morph-target[@{self._name}]") is not None:
            raise ValueError(f"{self._name} already has morph targets and cannot take a track")
        if self._name in ("d", "points") and self._owner.find("skin") is not None:
            raise ValueError(f"skinned {self._name} takes morph targets instead of tracks")
        _check_fill("track", fill)
        batch = _batch(f"{self._label} keys", keys, form="(frame or seconds, value) pairs")
        if len(batch) < 2:
            raise ValueError(f"expected at least two {self._label} keys")
        track = ET.Element("animate", attributeName=self._name, fill=fill)
        if repeat is not None:
            track.set("repeatCount", _integer("track repeat", repeat, 1))
        segments: Sequence[_Ease]
        if isinstance(ease, (Spline, str)):
            # A str is itself a Sequence, but here it always names one ease.
            segments = (ease,) * (len(batch) - 1)
        else:
            segments = _batch("ease", ease, form="hold, linear or Spline values")
        if len(segments) != len(batch) - 1:
            raise ValueError(f"{self._label} needs one outgoing ease per interval "
                             f"({len(batch) - 1} for {len(batch)} keys)")
        first = previous = Fraction(0)
        for i, row in enumerate(batch):
            pair = _pair_values(f"{self._label} keys[{i}] (frame or seconds, value)", row)
            # List pairs lose positional typing. Each encoder checks its own slot.
            at = cast(_Address, pair[0])
            value = cast(_T, pair[1])
            with _item(f"{self._label} keys[{i}].time"):
                label, address = _address(at)
            instant = _resolve(at, self._timed)
            if i == 0:
                first = instant
            elif instant <= previous:
                raise ValueError(
                    f"{self._label} key times must be strictly increasing. "
                    f"keys[{i - 1}] at {previous}s and keys[{i}] at {instant}s "
                    f"resolve at {self._timed} fps."
                )
            with _item(f"keys[{i}].value"):
                encoded = self._encode_key(at, value)
            if i:
                with _item(f"{self._label} ease[{i - 1}]"):
                    _outgoing(track[-1], segments[i - 1])
                if track[-1].get("ease") != "hold":
                    with _item(f"keys[{i - 1}] to keys[{i}]"):
                        self._check_interval(track[-1].attrib["value"], encoded)
            ET.SubElement(track, "key", {label: address, "value": encoded})
            previous = instant
        if action is not None:
            if first + (previous - first) * (repeat or 1) > action._duration:
                raise ValueError(
                    f"local {self._name} keys and repeats must fit the action duration "
                    f"of {action._node.attrib['dur']}"
                )
            track.set("action", action._node.attrib["id"])
        if not overlap and self._track() is not None:
            raise ValueError(f"{self._label} already has a track. Use overlap=True to add another.")
        self._owner.append(track)
        return _Track(self, track)

    @overload
    def set_key(self, *, frame: int, value: _T) -> None: ...

    @overload
    def set_key(self, *, at: _Address, value: _T) -> None: ...

    def set_key(
        self, *, value: _T, frame: int | None = None, at: _Address | None = None,
    ) -> None:
        """Edit the sole ordinary track. For actions or overlaps use the returned track.

        Keep each track when you create it, e.g. track = prop.hold(keys).
        If you lost it, rebuild from your script and use the new track's set_key.
        """
        self._set_key(None, frame, at, value)

    def _set_key(
        self, track: ET.Element | None, frame: int | None, at: _Address | None, value: _T,
    ) -> None:
        if (at is None) == (frame is None):
            raise TypeError("set_key needs either frame= or at=")
        if frame is not None:
            _integer("frame", frame)
            at = frame
        assert at is not None
        label, address = _address(at)
        if track is None:
            tracks = self._owner.findall(f"animate[@attributeName='{self._name}']")
            if len(tracks) > 1:
                paint = " on this solid fill or stroke" if self._owner.tag == "solid" else ""
                raise ValueError(
                    f"multiple {self._label} tracks{paint}. "
                    "Keep the returned track at creation (e.g. track = prop.hold(keys)) "
                    "and call track.set_key. If you lost it, rebuild from your script "
                    "and share the new tracks."
                )
            if tracks:
                track = tracks[0]
                if (action := track.get("action")) is not None:
                    raise ValueError(
                        f"The {self._label} track belongs to action {action!r}. "
                        "Keep the returned track when binding the action and call its set_key."
                    )
        if track is not None:
            for i, key in enumerate(track):
                if key.get(label) == address:
                    encoded = self._encode_key(at, value)
                    if i and track[i - 1].get("ease") != "hold":
                        self._check_interval(track[i - 1].attrib["value"], encoded)
                    if i + 1 < len(track) and key.get("ease") != "hold":
                        self._check_interval(encoded, track[i + 1].attrib["value"])
                    key.set("value", encoded)
                    return
        message = f"no {self._label} key at {label} {address}"
        if track is None:
            message += (
                ". This property has no track. set_key only replaces existing keys. "
                "A new track needs at least two keys."
            )
        elif self._timed is not None:
            message += _address_hint(track, at, self._timed)
        raise ValueError(message)


class _Keyable(_HeldProperty[_T]):
    """A property that can also interpolate between keys."""

    __slots__ = ()

    def linear(
        self, keys: _Keys[_T], *, fill: _Fill = "remove",
        repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Interpolate a list or tuple of at least two (frame or seconds, value) pairs.

        Each pair is a list or tuple, in strictly increasing time order.
        The Sequence hint is broader than accepted inputs. Copy a UserList
        with list(keys), or use [(t, v) for t, v in keys] for iterator rows.
        The underlying value resumes at the last key unless you use fill="freeze".
        Keep the returned track for set_key.
        """
        return self._add(keys, "linear", fill, repeat, overlap)

    def animate(
        self, keys: _Keys[_T], *, ease: _Ease | Sequence[_Ease],
        fill: _Fill = "remove", repeat: int | None = None, overlap: bool = False,
    ) -> _Track[_T]:
        """Pass a list or tuple of at least two (frame or seconds, value) pairs.

        Each pair is a list or tuple, in strictly increasing time order.
        The Sequence hints are broader than accepted inputs. Copy a UserList
        with list(keys) or list(ease). Use [(t, v) for t, v in keys] for iterator rows.
        Choose "hold", "linear" or Spline as one ease for all intervals or
        supply a list or tuple with one ease per interval. Keep the track for set_key.
        """
        return self._add(keys, ease, fill, repeat, overlap)


class _Property(_Keyable[_T]):
    """An interpolated property that can take morph targets instead of tracks."""

    __slots__ = ()

    def target(
        self, morph: nothing._morph._Morph, value: _T, *, at: float = 1,
    ) -> nothing._morph._Target[_T]:
        """Set an absolute target at weight 1, then add stops between 0 and 1.

        Keep the returned handle and call set(value) to revise only that stop.
        """
        return nothing._morph._target(self, morph, value, at)
