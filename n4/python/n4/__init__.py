"""Validate and edit N4's authored NCF sources through the native CLI."""

import fcntl
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile


INDEX = "composition.timeline"


class NativeError(ValueError):
    """The native project or NCF reader rejected an operation."""


class ConcurrentEditError(RuntimeError):
    """The scene on disk changed after this editor read it."""


class Project:
    """An indexed timeline or standalone NCF master."""

    @classmethod
    def open(cls, path, *, n4=None):
        entry = Path(path).resolve()
        if entry.is_dir():
            entry = entry / INDEX
        if entry.name != INDEX and entry.suffix != ".nothing":
            raise ValueError(f"Expected a composition folder, {INDEX}, or .nothing scene: {entry}")
        return cls(entry, n4 or os.environ.get("N4_BIN", "n4"))

    def __init__(self, entry, binary):
        self.entry = entry
        self._binary = os.fspath(binary)
        index = self.validate()
        self._files = {key: value for key, value in index["detail_files"].items()
                       if Path(value).suffix == ".nothing"}
        self.scenes = tuple(self._files)

    def _run(self, command, *options, candidate=None):
        try:
            result = subprocess.run([self._binary, command, self.entry, *options],
                                    input=candidate, capture_output=True)
        except FileNotFoundError as error:
            raise FileNotFoundError(
                f"N4 executable {self._binary!r} was not found. Set N4_BIN or pass n4= to Project.open."
            ) from error
        if result.returncode:
            problem = result.stderr.decode(errors="replace").strip()
            raise NativeError(f"{self.entry}: {problem or f'n4 {command} exited {result.returncode}'}")
        return json.loads(result.stdout)

    def validate(self):
        """Validate the saved project and return the native scene index."""
        return self._run("validate")

    def scene(self, scene_id):
        """Open the authored scene with this project-relative identifier."""
        if scene_id not in self._files:
            raise KeyError(f"{self.entry}: no scene {scene_id!r}")
        return Scene(self, scene_id, self.entry.parent / self._files[scene_id])


class Scene:
    """Pending NCF source with a saved baseline for concurrent write detection."""

    def __init__(self, project, scene_id, path):
        self.project = project
        self.id = scene_id
        self.path = path
        self._accepted = path.read_bytes()
        self.source = self._accepted.decode("utf-8")

    def set_attribute(self, elements, name, value):
        """Patch one authored attribute by its zero-based element-child path."""
        path = tuple(elements)
        if any(type(index) is not int or index < 0 for index in path):
            raise ValueError("Element indexes must be non-negative integers")
        options = ["--detail", self.id, f"--attribute={name}", f"--value={value}"]
        if path:
            options.extend(["--element", ",".join(map(str, path))])
        patched = self.project._run("patch-detail", *options, candidate=self.source.encode("utf-8"))
        self.source = patched["source"]

    def validate(self):
        """Validate the pending scene in the project that uses it."""
        return self.project._run("validate", "--detail", self.id, candidate=self.source.encode("utf-8"))

    def _check_revision(self):
        try:
            matches = self.path.read_bytes() == self._accepted
        except FileNotFoundError:
            matches = False
        if not matches:
            raise ConcurrentEditError(f"{self.path} changed on disk. Reopen the scene before saving.")

    def write(self):
        """Validate and atomically save the source. Return whether bytes changed."""
        candidate = self.source.encode("utf-8")
        if candidate == self._accepted:
            self._check_revision()
            return False
        with self.path.with_name(self.path.name + ".lock").open("ab") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self._check_revision()
            self.project._run("validate", "--detail", self.id, candidate=candidate)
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
