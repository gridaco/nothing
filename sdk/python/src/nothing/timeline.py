"""Author new .timeline projects in memory (experimental).

Use Timeline.place for a track, Scene.sequence for a layer inside artwork,
and nothing.edit.Composition for overlapping shots inside a drawing.
All row addresses count frames of this timeline, even the source in-point.
"""

from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, replace
from fractions import Fraction
import json
import posixpath
import re
from typing import overload

from ._batches import _mapping
from ._frames import _OMITTED, _check_frames, _crop_frames
from ._properties import _U32_MAX, _identifier, _integer, _resolve, _source_time, _span
from ._scene import Drawing
from ._source import _positive
from .animation import _Address, _Seconds, seconds

__all__ = ["Timeline"]

_INDEX = "composition.timeline"


def _track(track: str) -> None:
    if not isinstance(track, str):
        raise TypeError("track must be a string such as V1 or A3")
    if not re.fullmatch(r"[VA][1-9][0-9]{0,9}", track) or int(track[1:]) > _U32_MAX:
        raise ValueError("use V1 for picture, V2 and up for overlays or A1 and up for sound")


def _kind(path: str) -> str:
    if not isinstance(path, str):
        raise TypeError("use a project-relative string path such as 'sky.nothing'")
    parts = path.split("/")
    if (any(p in ("", ".") for p in parts) or re.search(r'["\\\x00-\x1f\x7f-\x9f\ud800-\udfff]', path)
            or re.match(r"^[A-Za-z]:", path)):
        raise ValueError(f"invalid relative source {path!r}. Use / between path components")
    stem, _, suffix = parts[-1].rpartition(".")
    if "." not in parts[-1] or parts[-1] == "..":
        for p in parts:
            if p != "..":
                _identifier("composition folder", p)
        return "timeline"
    if suffix.lower() in {"xml", "json", "timeline", "n4"}:
        raise ValueError("use a .nothing scene or the name of a composition folder")
    return "scene" if stem and suffix == "nothing" else "media"


def _quoted(value: str) -> str:
    if not isinstance(value, str):
        raise TypeError("a name or label must be a string")
    if re.search(r"[\ud800-\udfff]", value):
        raise ValueError("use valid Unicode for names and labels")
    return json.dumps(value, ensure_ascii=False)


def _cue(at: _Address) -> str:
    text = _span("marker", at)
    if isinstance(at, _Seconds) and max(at.value.as_integer_ratio()) >= 2**53:
        raise ValueError("marker seconds must fit the exact 53-bit integer range")
    return text


@dataclass(frozen=True, slots=True)
class _Marker:
    name: str
    at: _Address
    end: _Address | None
    label: str | None

    def line(self) -> str:
        time = f"at {_cue(self.at)}" if self.end is None else f"range [{_cue(self.at)},{_cue(self.end)})"
        label = "" if self.label is None else " " + _quoted(self.label)
        return f"marker {self.name} {time}{label}"


@dataclass(frozen=True, slots=True)
class _Row:
    source: str
    track: str
    start: int
    duration: int
    source_start: int

    @property
    def end(self) -> int:
        return self.start + self.duration

    def line(self, folder: str) -> str:
        # Paths in a bundle all start from the project root. Rebase the
        # reference only, never rewrite paths inside a supplied drawing.
        path = "../" * (folder.count("/") + 1) + self.source if folder else self.source
        if "#" in path or any(c.isspace() for c in path):
            path = f'"{path}"'
        suffix = f" in {self.source_start}" if self.source_start else ""
        return f"[{self.start},{self.end}) {self.track} {path}{suffix}"


class _Placement:
    """One occurrence. Its source, track and current window are read-only."""

    __slots__ = ("_owner", "_row", "_markers")

    def __init__(self, owner: Timeline, row: _Row):
        self._owner = owner
        self._row = row
        self._markers: list[_Marker] = []

    @property
    def source(self) -> str:
        """Project-relative source path shared by any other rows using this source."""
        return self._row.source

    @property
    def track(self) -> str:
        """Track name, such as V1 for picture or A1 for sound."""
        return self._row.track

    @property
    def start(self) -> int:
        """First active frame on the timeline."""
        return self._row.start

    @property
    def end(self) -> int:
        """Exclusive timeline end, equal to start plus duration."""
        return self._row.end

    @property
    def duration(self) -> int:
        """Number of active timeline frames in this window."""
        return self._row.duration

    @property
    def source_start(self) -> int:
        """Source in-point measured in timeline frames, even if the source rate differs."""
        return self._row.source_start

    def source_time(self, at: _Address) -> _Seconds:
        """Map an active parent frame or seconds(...) to exact seconds in this source."""
        return _source_time(at, self._owner.fps, self.start, self.duration, self.source_start)

    def replace_window(self, *, start: int, duration: int, source_start: int) -> None:
        """Set all three times in timeline frames, including when extending this row."""
        row = replace(self._row, start=start, duration=duration, source_start=source_start)
        self._row = self._owner._checked(row, self)

    @overload
    def crop(self, *, start: int, end: int = ...) -> None: ...

    @overload
    def crop(self, *, end: int) -> None: ...

    def crop(self, *, start: int = _OMITTED, end: int = _OMITTED) -> None:
        """Crop to absolute timeline frames [start, end). Retained samples stay put."""
        first, stop = _crop_frames(f"{self.track} row", self.start, self.end, start, end)
        self._row = self._owner._checked(self._portion(first, stop), self)

    def trim(self, *, start: int | None = None, end: int | None = None) -> None:
        """Compatibility spelling of crop. Missing or None edges stay fixed."""
        self.crop(start=self.start if start is None else start, end=self.end if end is None else end)

    def move(self, *, start: int) -> None:
        """Change the timeline start, preserving source time and duration."""
        self.replace_window(start=start, duration=self.duration, source_start=self.source_start)

    def slip(self, *, source_start: int) -> None:
        """Change just the in-point, in timeline frames."""
        self.replace_window(start=self.start, duration=self.duration, source_start=source_start)

    def marker(
        self, name: str, *, at: _Address, end: _Address | None = None, label: str | None = None,
    ) -> None:
        """Attach a source-time point or range. A trim can hide it without deleting it."""
        self._owner._mark(self._markers, _Marker(name, at, end, label))

    def _portion(self, first: int, stop: int, shift: int = 0) -> _Row:
        return replace(self._row, start=first + shift, duration=stop - first,
                       source_start=self.source_start + (first - self.start))


class Timeline:
    """A new editable project index. No files are read or written.

    Use place() for each picture or sound, marker() for ruler cues, and
    files() to collect a project. Build an independent edit with excerpt()
    or replace_source(). Hand it off with nothing.delivery.deliver().
    """

    __slots__ = ("_size", "_fps", "_name", "_clips", "_switches", "_markers", "_ids")

    def __init__(self, width: int, height: int, *, fps: int | Fraction, name: str | None = None):
        for axis, value in (("width", width), ("height", height)):
            _integer(axis, value, 1)
            if value > 8192:
                raise ValueError(f"{axis} must be in [1, 8192]")
        _positive("fps", fps)
        if fps > 240 or max(fps.numerator, fps.denominator) > _U32_MAX:
            raise ValueError("use fps up to 240 with unsigned 32-bit numerator and denominator")
        if name is not None:
            _quoted(name)
            if not name.strip() or re.search(r"[\x00-\x1f\x7f-\x9f]", name):
                raise ValueError("a composition name must be nonblank without control characters")
        self._size = width, height
        self._fps = Fraction(fps)
        self._name = name
        self._clips: list[_Placement] = []
        self._switches: dict[str, bool] = {}
        self._markers: list[_Marker] = []
        self._ids: set[str] = set()

    @property
    def fps(self) -> Fraction:
        """Exact timeline frames per second, including for row in-points."""
        return self._fps

    @property
    def duration(self) -> int:
        """Greatest exclusive end across all placements, including disabled tracks."""
        return max((c.end for c in self._clips), default=0)

    @property
    def placements(self) -> tuple[_Placement, ...]:
        """Current handles in timeline order, picture before sound at the same start."""
        return tuple(sorted(self._clips, key=lambda c: (c.start, c.track[0] == "A", int(c.track[1:]))))

    def track(self, track: str, *, enabled: bool) -> None:
        """Turn an overlay or sound track on or off without removing its rows."""
        _track(track)
        if track == "V1":
            raise ValueError("V1 cannot be switched off or on. Use an overlay or sound track")
        if type(enabled) is not bool:
            raise TypeError("enabled must be True or False")
        self._switches[track] = enabled

    def place(
        self, source: str, *, start: int, duration: int, track: str = "V1", source_start: int = 0,
    ) -> _Placement:
        """Use a project-relative path. All three times count integer timeline frames."""
        _track(track)
        kind = _kind(source)
        if track.startswith("A") and kind != "media":
            raise ValueError(f"{track} takes a sound or movie file. Put {source!r} on a picture track")
        if track.startswith("V") and track != "V1" and kind != "scene":
            raise ValueError(f"{track} needs a .nothing scene. Use V1 for {source!r}")
        return self._add(_Row(source, track, start, duration, source_start))

    def _checked(self, row: _Row, current: _Placement | None = None) -> _Row:
        _check_frames(f"{row.track} row", row.start, row.duration, row.source_start)
        _integer(f"{row.track} row source end", row.source_start + row.duration)
        for other in self._clips:
            if other is current or other.track != row.track:
                continue
            if row.start < other.end and row.end > other.start:
                raise ValueError(f"{row.track} [{row.start}, {row.end}) overlaps "
                                 f"{other.source!r} [{other.start}, {other.end})")
        return row

    def _add(self, row: _Row) -> _Placement:
        clip = _Placement(self, self._checked(row))
        self._clips.append(clip)
        return clip

    def marker(
        self, name: str, *, at: _Address, end: _Address | None = None, label: str | None = None,
    ) -> None:
        """Add a ruler cue, in frames or seconds(...). End is exclusive for a range."""
        self._mark(self._markers, _Marker(name, at, end, label))

    def _mark(self, group: list[_Marker], marker: _Marker) -> None:
        _identifier("marker", marker.name)
        if marker.name in self._ids:
            raise ValueError(f"marker {marker.name!r} already belongs to this timeline")
        marker.line()
        if marker.end is not None and self._frame(marker.at) >= self._frame(marker.end):
            raise ValueError("marker end must be later than its start")
        self._ids.add(marker.name)
        group.append(marker)

    def _frame(self, at: _Address) -> Fraction:
        return _resolve(at, self.fps) * self.fps

    def _shift(self, at: _Address, frames: int) -> _Address:
        return at + frames if isinstance(at, int) else seconds(at.value + Fraction(frames, self.fps))

    def _copy_settings(self) -> Timeline:
        result = Timeline(*self._size, fps=self.fps, name=self._name)
        result._switches.update(self._switches)
        return result

    def replace_source(self, source: str, replacement: str) -> Timeline:
        """Return a new edit with every direct use of this exact path replaced.

        Retain tracks, source windows and markers. Rebuild any excerpts from
        this edit. Delivery checks the new files with Nothing before handoff.
        """
        _kind(source)
        if not any(clip.source == source for clip in self._clips):
            raise ValueError(f"no direct placement of {source!r} in this timeline")
        out = self._copy_settings()
        for marker in self._markers:
            out._mark(out._markers, marker)
        for clip in self._clips:
            copy = out.place(replacement if clip.source == source else clip.source,
                             track=clip.track, start=clip.start, duration=clip.duration,
                             source_start=clip.source_start)
            for marker in clip._markers:
                out._mark(copy._markers, marker)
        return out

    def excerpt(self, *, start: int, duration: int) -> Timeline:
        """Take a new cut, rebasing ruler cues and preserving placement source clocks."""
        _integer("start", start)
        _integer("duration", duration, 1)
        end = start + duration
        if end > self.duration:
            raise ValueError(f"excerpt ends at {end}, beyond timeline end {self.duration}")
        out = self._copy_settings()
        for clip in self._clips:
            first, stop = max(start, clip.start), min(end, clip.end)
            if first < stop:
                copy = out._add(clip._portion(first, stop, -start))
                for marker in clip._markers:
                    out._mark(copy._markers, marker)
        if out.duration != duration:
            raise ValueError("excerpt ends in a gap. Place picture or sound through its last frame")
        for m in self._markers:
            t = self._frame(m.at)
            if m.end is None:
                if start <= t < end:
                    out.marker(m.name, at=self._shift(m.at, -start), label=m.label)
            elif t < end and self._frame(m.end) > start:
                first_at = self._shift(m.at, -start) if t >= start else 0
                last_at = self._shift(m.end, -start) if self._frame(m.end) <= end else duration
                out.marker(m.name, at=first_at, end=last_at, label=m.label)
        return out

    def with_gap(self, *, at: int, duration: int) -> Timeline:
        """Make room at a cut in a new edit. Resume each crossing source at the same instant.

        Ruler positions at or after the cut move with the edit. A range ending
        at the cut stays put. Split a straddling placement marker explicitly
        before calling this method, since it would need a second identity.
        """
        _integer("at", at)
        _integer("duration", duration, 1)
        if at >= self.duration:
            raise ValueError("insert before the end. Append a new placement for a later finish")
        _integer("new timeline end", self.duration + duration)
        out = self._copy_settings()
        for clip in self._clips:
            left = right = None
            if clip.start < at:
                left = out._add(clip._portion(clip.start, min(clip.end, at)))
            if clip.end > at:
                right = out._add(clip._portion(max(clip.start, at), clip.end, duration))
            pivot = clip.source_start + at - clip.start
            for m in clip._markers:
                if left is not None and right is not None and m.end is not None:
                    if self._frame(m.at) < pivot < self._frame(m.end):
                        raise ValueError(f"marker {m.name!r} crosses the split. Give each half its own ID")
                owner = left if right is None or (left is not None and self._frame(m.at) < pivot) else right
                assert owner is not None
                out._mark(owner._markers, m)
        for m in self._markers:
            first_at = self._shift(m.at, duration) if self._frame(m.at) >= at else m.at
            end = m.end
            if end is not None and self._frame(end) > at:
                end = self._shift(end, duration)
            out.marker(m.name, at=first_at, end=end, label=m.label)
        return out

    def index(self) -> bytes:
        """Return the UTF-8 bytes of composition.timeline, without opening any sources."""
        return self._index("")

    def _index(self, folder: str) -> bytes:
        if not self._clips:
            raise ValueError("place at least one source before exporting a timeline")
        width, height = self._size
        name = "" if self._name is None else " name " + _quoted(self._name)
        lines = ["#timeline 0.9",
                 f"composition fps {self.fps.numerator}/{self.fps.denominator} size {width}x{height}{name}"]
        for track, enabled in sorted(self._switches.items()):
            lines.append(f"track {track} {'on' if enabled else 'off'}")
        lines.extend(m.line() for m in sorted(self._markers, key=lambda m: self._frame(m.at)))
        for clip in self.placements:
            lines.append(clip._row.line(folder))
            lines.extend("  " + m.line() for m in clip._markers)
        return ("\n".join(lines) + "\n").encode("utf-8")

    def files(
        self, *, drawings: Mapping[str, Drawing] | None = None,
        timelines: Mapping[str, Timeline] | None = None,
    ) -> dict[str, bytes]:
        """Bundle drawings by filename and additional timelines by folder, all root-relative.

        Pass a mapping for each table or None to omit it. Each mapping is read
        once. Child timelines can also be standalone alternate edits. Other
        resources stay external. Only supplied child windows can be checked here.
        """
        drawings = {} if drawings is None else _mapping("drawings", drawings)
        timelines = {} if timelines is None else _mapping("timelines", timelines)
        edits: dict[str, Timeline] = {"": self}
        for folder, child in timelines.items():
            if _kind(folder) != "timeline" or ".." in folder.split("/"):
                raise ValueError(f"use a project folder name for {folder!r}")
            if not isinstance(child, Timeline):
                raise TypeError(f"timelines[{folder!r}] needs a Timeline")
            edits[folder] = child
        result: dict[str, bytes] = {}
        for path, drawing in drawings.items():
            if _kind(path) != "scene" or ".." in path.split("/"):
                raise ValueError(f"use a project-relative .nothing filename for {path!r}")
            if not isinstance(drawing, Drawing):
                raise TypeError(f"drawings[{path!r}] needs a frozen Drawing")
            result[path] = drawing.ncf()
        checked: set[str] = set()

        def visit(folder: str, parents: tuple[str, ...]) -> None:
            if folder in checked:
                return
            if folder in parents:
                chain = " -> ".join(p or "." for p in (*parents, folder))
                raise ValueError(f"composition cycle: {chain}")
            edit = edits[folder]
            for clip in edit._clips:
                child_path = posixpath.normpath(clip.source)
                if child_path == ".":
                    child_path = ""
                if child_path not in edits:
                    continue
                child = edits[child_path]
                if child.fps != edit.fps or child._size != edit._size:
                    raise ValueError(f"{child_path!r} must match its parent fps and canvas")
                if clip.source_start + clip.duration > child.duration:
                    raise ValueError(f"placement exceeds {child_path!r} duration of {child.duration} frames")
                visit(child_path, (*parents, folder))
            result[posixpath.join(folder, _INDEX)] = edit._index(folder)
            checked.add(folder)

        for folder in edits:
            visit(folder, ())
        for path in result:
            parent = posixpath.dirname(path)
            while parent:
                if parent in result:
                    raise ValueError(f"{parent!r} cannot be both file and directory")
                parent = posixpath.dirname(parent)
        return result
