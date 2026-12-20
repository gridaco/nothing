"""Validate and edit authored NCF sources through the native CLI."""

from __future__ import annotations

from collections.abc import Iterable
from typing import Any
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from ._native import _cli


__all__ = ["Project", "ConcurrentEditError", "NativeError"]

INDEX = "composition.timeline"


class NativeError(ValueError):
    """The native project or NCF reader rejected an operation."""


class ConcurrentEditError(RuntimeError):
    """The scene on disk changed after this editor read it."""


class Project:
    """An indexed timeline or standalone NCF master. Use Project.open() to read it.

    entry — Path to the composition index or standalone drawing.
    scenes — Project-relative scene identifiers accepted by scene().
    """

    entry: Path
    scenes: tuple[str, ...]

    @classmethod
    def open(cls, path: str | os.PathLike[str], *, executable: str | os.PathLike[str] | None = None) -> Project:
        """Read a saved film or standalone scene through the native CLI."""
        entry = Path(path).resolve()
        if entry.is_dir():
            entry = entry / INDEX
        if entry.name != INDEX and entry.suffix != ".nothing":
            raise ValueError(f"Expected a composition folder, {INDEX}, or .nothing scene: {entry}")
        return cls(entry, _cli(executable or None))

    def __init__(self, entry: Path, binary: str | os.PathLike[str]) -> None:
        self.entry = entry
        self._binary = os.fspath(binary)
        index = self.validate()
        self._files = {key: value for key, value in index["detail_files"].items()
                       if Path(value).suffix == ".nothing"}
        self.scenes = tuple(self._files)

    def _run(self, command: str, *options: str, candidate: bytes | None = None) -> dict[str, Any]:
        try:
            result = subprocess.run([self._binary, command, self.entry, *options],
                                    input=candidate, capture_output=True)
        except FileNotFoundError as error:
            raise FileNotFoundError(
                f"Native executable {self._binary!r} was not found. Set NOTHING_BIN or pass executable= to Project.open."
            ) from error
        if result.returncode:
            problem = result.stderr.decode(errors="replace").strip()
            raise NativeError(f"{self.entry}: {problem or f'{Path(self._binary).name} {command} exited {result.returncode}'}")
        index: dict[str, Any] = json.loads(result.stdout)
        return index

    def validate(self) -> dict[str, Any]:
        """Validate the saved project and return the native scene index."""
        return self._run("check")

    def scene(self, scene_id: str) -> Scene:
        """Open the authored scene with this project-relative identifier."""
        if scene_id not in self._files:
            raise KeyError(f"{self.entry}: no scene {scene_id!r}")
        return Scene(self, scene_id, self.entry.parent / self._files[scene_id])


class Scene:
    """Pending NCF source with a saved baseline for concurrent write detection.

    project — Project used for validation and native edits.
    id — Scene identifier passed to project.scene().
    path — File that write() will check against the original bytes before saving.
    source — Editable NCF text. Changes stay in memory until write() succeeds.
    """

    project: Project
    id: str
    path: Path
    source: str

    def __init__(self, project: Project, scene_id: str, path: Path) -> None:
        self.project = project
        self.id = scene_id
        self.path = path
        self._accepted = path.read_bytes()
        self.source = self._accepted.decode("utf-8")

    def set_attribute(self, elements: Iterable[int], name: str, value: str | int | float) -> None:
        """Patch one authored attribute by its zero-based element-child path."""
        path = tuple(elements)
        if any(type(index) is not int or index < 0 for index in path):
            raise ValueError("Element indexes must be non-negative integers")
        options = ["--detail", self.id, f"--attribute={name}", f"--value={value}"]
        if path:
            options.extend(["--element", ",".join(map(str, path))])
        patched = self.project._run("patch-detail", *options, candidate=self.source.encode("utf-8"))
        self.source = patched["source"]

    def validate(self) -> dict[str, Any]:
        """Validate the pending scene in the project that uses it."""
        return self.project._run("check", "--detail", self.id, candidate=self.source.encode("utf-8"))

    def _check_revision(self) -> None:
        try:
            matches = self.path.read_bytes() == self._accepted
        except FileNotFoundError:
            matches = False
        if not matches:
            raise ConcurrentEditError(f"{self.path} changed on disk. Reopen the scene before saving.")

    def write(self) -> bool:
        """Validate and atomically save the source. Return whether bytes changed."""
        candidate = self.source.encode("utf-8")
        if candidate == self._accepted:
            self._check_revision()
            return False
        import fcntl

        with self.path.with_name(self.path.name + ".lock").open("ab") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self._check_revision()
            self.project._run("check", "--detail", self.id, candidate=candidate)
            permissions = stat.S_IMODE(self.path.stat().st_mode)
            with tempfile.NamedTemporaryFile(dir=self.path.parent, prefix=f".{self.path.stem}-",
                                             delete=False) as stage:
                staged = Path(stage.name)
                try:
                    stage.write(candidate)
                    stage.flush()
                    os.fchmod(stage.fileno(), permissions)
                    os.fsync(stage.fileno())
                    self._check_revision()
                    os.replace(staged, self.path)
                finally:
                    staged.unlink(missing_ok=True)
            self._accepted = candidate
            return True
