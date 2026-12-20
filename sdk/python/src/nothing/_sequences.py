"""One placement on its parent's clock. Inline artwork has its own timeline."""

from __future__ import annotations

from dataclasses import dataclass, replace
from fractions import Fraction
from typing import Never, cast, overload
from xml.etree import ElementTree as ET

from . import _geometry
from ._attachment import _Context, _Insertion
from ._batches import _batch, _pair_values
from ._brush import _href
from ._frames import _OMITTED
from ._properties import (
    _Clock, _Keys, _Point, _Property, _identifier, _integer, _number, _read_span, _resolve,
    _source_time, _span,
)
from ._transform import _Drawable, _SequenceBlend
from .animation import _Address, _Seconds, seconds


def _parameter(value: float | _Keys[float], fps: _Clock) -> str:
    if isinstance(value, (int, float)):
        return _number("parameter", value)
    keys = _batch("parameter keys", value, form="(source frame or seconds, value) pairs")
    if not keys:
        raise ValueError("supply at least one parameter key")
    encoded: list[str] = []
    # For a file reference the source rate is unknown. Check the ordering
    # within each unit and let Nothing resolve cross-unit comparisons on load.
    last: dict[str, Fraction] = {}
    for i, row in enumerate(keys):
        field = f"parameter keys[{i}]"
        pair = _pair_values(f"{field} (source frame or seconds, value)", row)
        at = cast(_Address, pair[0])
        address = _span(f"{field}.time", at)
        if fps is None:
            unit, instant = address[-1], Fraction(address[:-1])
        else:
            unit, instant = "s", _resolve(at, fps)
        if (encoded and not instant) or (unit in last and instant <= last[unit]):
            raise ValueError(f"{field} at {address} is out of order. Parameter key times must strictly increase")
        last[unit] = instant
        number = _number(f"{field}.value", cast(float, pair[1]))
        encoded.append(f"{number}@{address}")
    return ",".join(encoded)


class _Picture(_Drawable[_SequenceBlend]):
    """Shared placement controls for authored sequences and checked shots."""

    __slots__ = ()

    def _source_clock(self, name: str, *, action: bool) -> _Clock:
        if not self._root.get("href", "").lower().endswith(".nothing"):
            raise ValueError("a saved performance requires a referenced .nothing sequence")
        _identifier("action" if action else "parameter", name)
        return None

    def _assign(self, name: str, value: str | None) -> None:
        node = self._root.find("performance")
        if node is None:
            if value is None:
                return
            node = ET.SubElement(self._root, "performance")
        inputs = dict(item.split("=", 1) for item in node.get("inputs", "").split())
        if value is None:
            inputs.pop(name, None)
        else:
            inputs[name] = value
        if inputs:
            node.set("inputs", " ".join(f"{k}={v}" for k, v in sorted(inputs.items())))
        else:
            self._root.remove(node)

    def parameter(self, name: str, value: float | _Keys[float] | None) -> None:
        """Direct a copy of a .nothing source. Pass None to restore the source weight.

        Give one number or a list or tuple of one or more (source frame
        or seconds, value) pairs. Each pair is a list or tuple. Times must
        strictly increase. The reader interpolates linearly, holds both ends
        and clamps to the source range.
        """
        fps = self._source_clock(name, action=False)
        self._assign(name, None if value is None else _parameter(value, fps))

    @overload
    def delay(self, action: str, *, frames: int) -> None: ...

    @overload
    def delay(self, action: str, *, seconds: _Seconds) -> None: ...

    def delay(
        self, action: str, *, frames: int | None = None, seconds: _Seconds | None = None,
    ) -> None:
        """Shift all plays of a source action on this copy only. Zero clears the delay."""
        self._source_clock(action, action=True)
        if (frames is None) == (seconds is None):
            raise TypeError("supply either frames= or seconds= for a delay")
        if frames is not None:
            encoded = _integer("delay frames", frames)
            delay = encoded + "f" if frames else None
        else:
            if type(seconds) is not _Seconds:
                raise TypeError("use seconds(...) for a delay in seconds")
            delay = str(seconds) if seconds.value else None
        self._assign(f"{action}.delay", delay)

    def _encode_gain(self, value: float) -> str:
        self._check_effect()
        return _number("gain", value, length=True)

    @property
    def gain(self) -> _Property[float]:
        """Linear amplitude in parent time. Zero mutes, one leaves it unchanged."""
        return _Property(self._root, self._timed, "gain", self._encode_gain)

    def _set_gain(self, gain: float | None) -> None:
        if gain is not None:
            self._root.set("gain", self._encode_gain(gain))


def _in_point(value: _Seconds) -> str:
    if type(value) is not _Seconds:
        raise TypeError("sequence source_start requires seconds(...), independent of the parent fps")
    return str(value)


def _window(start: _Address, duration: _Address, source_start: _Seconds) -> dict[str, str]:
    return {
        "begin": _span("sequence start", start),
        "dur": _span("sequence duration", duration, positive=True),
        "source-start": _in_point(source_start),
    }


@dataclass(frozen=True, slots=True, eq=False)
class _Sequence(_Picture):
    _root: ET.Element
    _timed: _Clock
    _context: _Context

    def source_time(self, at: _Address) -> _Seconds:
        """Map a parent frame or seconds(...) to exact source seconds.

        The start maps to source_start. A time outside the window, including
        the exclusive end, raises ValueError.
        """
        assert self._timed is not None
        attrs = self._root.attrib
        return _source_time(at, self._timed, _read_span(attrs["begin"]),
                            _read_span(attrs["dur"]), _read_span(attrs["source-start"]))

    @overload
    def crop(self, *, start: _Address, end: _Address = ...) -> None: ...

    @overload
    def crop(self, *, end: _Address) -> None: ...

    def crop(self, *, start: _Address = _OMITTED, end: _Address = _OMITTED) -> None:
        """Keep [start, end) on the parent clock. Supply either edge or both."""
        if start is _OMITTED and end is _OMITTED:
            raise TypeError("sequence.crop requires start= or end= in frames or seconds(...)")
        if start is not _OMITTED:
            _span("sequence crop start", start)
        if end is not _OMITTED:
            _span("sequence crop end", end)
        fps = self._timed
        assert fps is not None
        attrs = self._root.attrib
        begin, duration = _read_span(attrs["begin"]), _read_span(attrs["dur"])
        left = _resolve(begin, fps)
        right = left + _resolve(duration, fps)
        first = left if start is _OMITTED else _resolve(start, fps)
        stop = right if end is _OMITTED else _resolve(end, fps)
        if not left <= first < stop <= right:
            raise ValueError(
                f"sequence.crop [{first}s, {stop}s) must be nonempty and inside [{left}s, {right}s). "
                "Use replace_window to extend it."
            )
        if first == left and stop == right:
            return

        # Frame and second durations respond differently to a later scene rate edit.
        width = stop - first
        frames = width * fps
        span = (frames.numerator if type(duration) is int and frames.denominator == 1
                else seconds(width))
        new_start = begin if first == left else start
        head = _source_time(new_start, fps, begin, duration, _read_span(attrs["source-start"]))
        self.replace_window(start=new_start, duration=span, source_start=head)

    def move(self, *, start: _Address) -> None:
        """Set the absolute parent start, keeping duration and source selection."""
        self._root.set("begin", _span("sequence start", start))

    def slip(self, *, source_start: _Seconds) -> None:
        """Set the absolute source in-point without moving or resizing the cut.

        Pass seconds(...) from nothing.animation, even at a whole frame.
        A plain frame number raises TypeError and leaves the selection intact.
        """
        self._root.set("source-start", _in_point(source_start))

    def replace_window(self, *, start: _Address, duration: _Address, source_start: _Seconds) -> None:
        """Replace the whole selection, including when extending it.

        Use parent frames or seconds(...) for start and positive duration.
        The source_start always takes seconds(...). On failure the old
        selection stays in place, ready for a retry on this handle.
        """
        self._root.attrib.update(_window(start, duration, source_start))

    def trim(self, *args: object, **kwargs: object) -> Never:
        """Retired. Choose an explicit timing edit."""
        raise TypeError(
            "sequence.trim was retired. Use move(start=...) for the old start-only edit, "
            "slip(source_start=seconds(...)) to shift the source, or "
            "replace_window(start=..., duration=..., source_start=...) to set all three. "
            "Use crop(start=..., end=...) to keep retained samples at their parent times."
        )


class _Inline(_Sequence):
    __slots__ = ()

    @property
    def content(self) -> _geometry._Container:
        """Draw in source time. The enclosing geometry still supplies the host."""
        return _geometry._Container(
            self._root, self._timed, replace(self._context, timeline=self._root)
        )


class _Sequences(_Insertion):
    __slots__ = ()

    @overload
    def sequence(
        self, href: str, *, start: _Address, duration: _Address,
        source_start: _Seconds = ..., gain: float | None = ..., order: float | None = ...,
        at: _Point | None = ..., scale: _Point | None = ..., rotation: float | None = ...,
        opacity: float | None = ..., pivot: _Point | None = ..., skew_x: float | None = ...,
        blend_mode: _SequenceBlend | None = ...,
    ) -> _Sequence: ...

    @overload
    def sequence(
        self, href: None = None, *, start: _Address, duration: _Address,
        source_start: _Seconds = ..., gain: float | None = ..., order: float | None = ...,
        at: _Point | None = ..., scale: _Point | None = ..., rotation: float | None = ...,
        opacity: float | None = ..., pivot: _Point | None = ..., skew_x: float | None = ...,
        blend_mode: _SequenceBlend | None = ...,
    ) -> _Inline: ...

    def sequence(
        self, href: str | None = None, *, start: _Address, duration: _Address,
        source_start: _Seconds = seconds(0), gain: float | None = None, order: float | None = None,
        at: _Point | None = None, scale: _Point | None = None, rotation: float | None = None,
        opacity: float | None = None, pivot: _Point | None = None, skew_x: float | None = None,
        blend_mode: _SequenceBlend | None = None,
    ) -> _Sequence:
        """Place a relative scene, movie or audio file, or omit href and draw on .content.

        Use frames or seconds(...) for start and duration. The source in-point
        always takes seconds(...). Animate the placement on the parent's clock.
        """
        if self._context.in_warp:
            raise ValueError("a sequence cannot be inside a warp")
        if self._timed is None:
            raise ValueError("a sequence requires a scene fps")
        node = ET.Element("sequence", _window(start, duration, source_start))
        placement: _Sequence
        if href is None:
            placement = _Inline(node, self._timed, self._context)
        else:
            path = _href(href)
            if ":" in path or path.split("/")[-1] in ("", ".", ".."):
                raise ValueError("sequence href must be a relative file path")
            node.set("href", path)
            placement = _Sequence(node, self._timed, self._context)
        placement._set_gain(gain)
        placement.transform(
            at=at, scale=scale, rotation=rotation, opacity=opacity, pivot=pivot,
            skew_x=skew_x, blend_mode=blend_mode, order=order,
        )
        self._insert(node)
        return placement
