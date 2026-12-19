"""Hand off trusted projects in fresh folders with the Nothing CLI (experimental).

deliver() stages explicit files and checks each edit. Save the receipt's
entries and sha256 to verify() a move in another process. inspect() reports
definitions and structural uses. The caller chooses which revision to accept.
"""

from __future__ import annotations

from collections.abc import Iterator, Mapping, Sequence, Set
from dataclasses import dataclass
from fractions import Fraction
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from types import MappingProxyType
from typing import Any

from ._batches import _item, _mapping, _snapshot
from ._native import _cli
from ._properties import _integer, _source_time
from .animation import _Address, _Seconds
from .timeline import _INDEX

__all__ = ["deliver", "inspect", "verify"]

_Path = str | os.PathLike[str]


@dataclass(frozen=True, slots=True)
class _Use:
    """One occurrence on the opened project clock, including its selected source head.

    path — Native path identifying this occurrence through the placement hierarchy.
    source — Definition ID accepted by the inspection's uses() method.
    track — Picture or sound track of the placement.
    enabled — Whether this occurrence is enabled in the inspected edit.
    start — First project frame in this window.
    end — Exclusive project frame at the end of the window.
    source_start — Source in-point measured in project frames.
    """

    path: str
    source: str
    track: str
    enabled: bool
    start: int
    end: int
    source_start: int
    _fps: Fraction

    def source_time(self, at: _Address) -> _Seconds:
        """Map a project address to exact source seconds inside this window."""
        return _source_time(at, self._fps, self.start, self.end - self.start, self.source_start)


@dataclass(frozen=True, slots=True)
class _Inspection:
    """Structural snapshot returned by inspect().

    fps — Exact project frames per second.
    duration — Total project length in frames.
    placements — Occurrences in native order, including nested and disabled rows.
    inputs — Absolute input paths, including dependencies without their own definition.
    missing_families — Names of required fonts Nothing could not resolve.
    definition_ids — Known definition keys, including sources with no active placement.
    """

    fps: Fraction
    duration: int
    placements: tuple[_Use, ...]
    inputs: tuple[Path, ...]
    missing_families: tuple[str, ...]
    definition_ids: frozenset[str]

    def uses(self, source: str) -> tuple[_Use, ...]:
        """Find occurrences in native order, including nested and disabled rows.

        Match an exact Nothing definition ID. For an empty result, membership in
        definition_ids distinguishes a known definition from an unknown ID.
        """
        if not isinstance(source, str):
            raise TypeError("source must be a string definition ID")
        return tuple(clip for clip in self.placements if clip.source == source)


def inspect(project: _Path, *, executable: _Path | None = None) -> _Inspection:
    """Check an edit or standalone drawing. Requires Nothing with inspect --check-inputs.

    The frozen definition_ids set holds the exact keys from this read, even
    for rows cropped out of every placement. Inputs are absolute file paths
    and can include artwork dependencies with no definition. Placements are
    structural uses in project frames, including children inside their parent's
    window. Missing installed fonts are reported here and fail delivery.
    """
    binary = _cli(executable)
    result = subprocess.run(
        [binary, "inspect", "--check-inputs", Path(project).absolute()],
        stdin=subprocess.DEVNULL, capture_output=True,
    )
    if result.returncode:
        detail = result.stderr.decode(errors="replace").strip()
        raise RuntimeError(f"{Path(binary).name} inspect --check-inputs failed for {project}\n{detail}")

    def array(value: object) -> list[Any]:
        if not isinstance(value, list):
            raise ValueError("expected an array")
        return value

    try:
        data = json.loads(result.stdout)
        definitions = data["definitions"]
        if not isinstance(definitions, dict) or not all(
            key and isinstance(detail, dict) for key, detail in definitions.items()
        ):
            raise ValueError("expected a table of definitions")
        numerator, denominator = array(data["fps"])
        duration = data["duration"]
        _integer("fps numerator", numerator, 1)
        _integer("fps denominator", denominator, 1)
        _integer("duration", duration, 1)
        fps = Fraction(numerator, denominator)

        def walk(rows: object) -> Iterator[_Use]:
            for row in array(rows):
                source = row["definition"]
                if not isinstance(source, str) or source not in definitions:
                    raise ValueError("unknown placement definition")
                path, track, enabled = row["path"], row["track"], row["enabled"]
                if not (isinstance(path, str) and path and isinstance(track, str) and track
                        and isinstance(enabled, bool)):
                    raise ValueError("invalid placement identity or state")
                first, end = array(row["project"])
                head = row.get("in", 0)
                _integer("start", first)
                _integer("end", end)
                _integer("in", head)
                if not first < end <= duration:
                    raise ValueError("invalid project window")
                yield _Use(path, source, track, enabled, first, end, head, fps)
                yield from walk(row.get("children", []))

        inputs = tuple(Path(path) for path in array(data["inputs"]))
        if not inputs or not all(p.is_absolute() for p in inputs):
            raise ValueError("expected absolute input paths")
        missing = tuple(item["family"] for item in array(data["fontReport"]["missingFamilies"]))
        if not all(isinstance(family, str) for family in missing):
            raise ValueError("expected missing font names")
        return _Inspection(fps, duration, tuple(walk(data["placements"])), inputs,
                           missing, frozenset(definitions))
    except (KeyError, ValueError, TypeError) as error:
        raise RuntimeError(f"invalid native inspect --check-inputs output for {project}") from error


def _member(name: str) -> None:
    if not isinstance(name, str):
        raise TypeError("use a project-relative string for each delivery filename")
    if (any(part in ("", ".", "..") for part in name.split("/"))
            or any(c in name for c in "\\:\0") or not name.isprintable()):
        raise ValueError(f"use a project-relative filename with / separators for {name!r}")


def _entry_names(field: str, values: Sequence[str]) -> tuple[str, ...]:
    if not isinstance(values, Sequence) or isinstance(
        values, (str, bytes, bytearray, memoryview, Mapping, Set)
    ):
        raise TypeError(f"{field} must be an ordered sequence of filenames. "
                        "Save a finite iterator as a tuple before the first attempt")
    names = _snapshot(field, values)
    for i, name in enumerate(names):
        with _item(f"{field}[{i}]"):
            _member(name)
    return names


def _digest(file: Path) -> str:
    with file.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


@dataclass(frozen=True, slots=True)
class _Receipt:
    """A record of delivered bytes and independently checked entry points.

    entries — Relative entry point paths to reopen after moving the delivery.
    sha256 — Map from relative file paths to expected hexadecimal SHA-256 digests.
    """

    sha256: Mapping[str, str]
    entries: tuple[str, ...]

    def verify(self, folder: _Path, *, executable: _Path | None = None) -> None:
        """Recheck contents, asset resolution and fonts at a recipient's location."""
        verify(folder, entries=self.entries, sha256=self.sha256, executable=executable)


def _check(
    root: Path, entries: tuple[str, ...], sha256: Mapping[str, str], executable: _Path | None,
) -> None:
    binary = _cli(executable)
    for entry in entries:
        result = inspect(root / entry, executable=binary)
        if result.missing_families:
            raise ValueError(f"{entry} needs missing fonts: {', '.join(result.missing_families)}")
        for path in result.inputs:
            relative = Path(os.path.relpath(path, root)).as_posix()
            if relative not in sha256 or path.resolve(strict=True) != root / relative:
                raise ValueError(f"{entry} uses an input outside the delivery: {path}")


def verify(
    folder: _Path, *, entries: Sequence[str], sha256: Mapping[str, str], executable: _Path | None = None,
) -> None:
    """Recheck a local delivery using both trusted fields from an earlier receipt.

    Pass the ordered entries, including repeated covers, and the filename
    mapping of 64 lowercase hex digits per file. Each composition.timeline,
    including the root, must appear once. Checks the recorded files and
    reopens every entry with Nothing. Returns None on success.

    Keep the original fields separately and exclude concurrent writes. This
    check cannot authenticate the sender or choose which covers to request.
    """
    requested = _entry_names("entries", entries)
    digests = _mapping("sha256", sha256)
    if _INDEX not in digests:
        raise ValueError(f"sha256 must include the root {_INDEX}")
    indexes = set()
    for name, digest in digests.items():
        _member(name)
        if not isinstance(digest, str):
            raise TypeError(f"sha256[{name!r}] must be a string")
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"sha256[{name!r}] must contain 64 lowercase hex digits")
        if Path(name).name == _INDEX:
            indexes.add(name)
    for entry in requested:
        if entry not in digests:
            raise ValueError(f"entries includes {entry!r} without a sha256 digest")
        if Path(entry).name == _INDEX:
            if entry not in indexes:
                raise ValueError(f"duplicate index in entries: {entry}")
            indexes.remove(entry)
        elif not entry.endswith(".nothing"):
            raise ValueError(f"entries requires a standalone .nothing drawing or {_INDEX}: {entry}")
    if indexes:
        raise ValueError(f"entries must include {min(indexes)}")

    root = Path(folder).resolve(strict=True)
    for name, digest in digests.items():
        path = root / name
        if path.resolve(strict=True) != path or not path.is_file():
            raise ValueError(f"expected a regular delivered file at {path}")
        if _digest(path) != digest:
            raise ValueError(f"delivered file changed: {name}")
    _check(root, requested, digests, executable)


def deliver(
    destination: _Path,
    files: Mapping[str, bytes],
    *,
    assets: Mapping[str, _Path] | None = None,
    also: Sequence[str] = (),
    executable: _Path | None = None,
) -> _Receipt:
    """Write a new, checked project folder. Never update an existing edit.

    Pass a mapping of project paths to bytes from Timeline.files() and
    optional assets mapping additional paths to local files, including
    licenses and bound fonts. Nothing checks every supplied composition.timeline,
    then any standalone drawings in also, preserving order and repeats.
    Use a reusable sequence such as also=("cover.nothing",) or a UserList.
    Save a finite iterator as a tuple before the first attempt.
    """
    target = Path(destination).absolute()
    if os.path.lexists(target):
        raise FileExistsError(f"choose a fresh delivery folder: {target}")
    files = _mapping("files", files)
    assets = {} if assets is None else _mapping("assets", assets)
    if _INDEX not in files:
        raise ValueError(f"include {_INDEX} from Timeline.files()")
    names = [*files, *assets]
    for name in names:
        _member(name)
        if name in files and name in assets:
            raise ValueError(f"duplicate delivery filename: {name}")
    names.sort()
    covers = _entry_names("also", also)
    for name in covers:
        if not name.endswith(".nothing") or (name not in files and name not in assets):
            raise ValueError(f"include the standalone drawing {name!r} in this delivery")
    entries = tuple(name for name in names if Path(name).name == _INDEX) + covers

    # Use an unpredictable root name so ../project/file cannot resolve
    # through a fixed staging basename and break on the first rename.
    with TemporaryDirectory(dir=target.parent, prefix=".nothing-") as temp:
        stage = Path(temp)
        digests = {}
        for name in names:
            path = stage / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as output:
                if name in files:
                    with _item(f"files[{name!r}]"):
                        output.write(files[name])
                else:
                    with _item(f"assets[{name!r}]"):
                        source = Path(assets[name])
                    if not source.is_file():
                        raise ValueError(f"{name} requires a regular asset file at {source}")
                    with source.open("rb") as stream:
                        shutil.copyfileobj(stream, output)
            digests[name] = _digest(path)

        _check(stage.resolve(), entries, digests, executable)
        if os.path.lexists(target):
            raise FileExistsError(f"choose a fresh delivery folder: {target}")
        stage.rename(target)
    return _Receipt(MappingProxyType(digests), entries)
