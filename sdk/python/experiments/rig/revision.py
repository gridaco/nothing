"""Trial host. Only the caller can publish a candidate, using Nothing's existing writer."""

from dataclasses import dataclass, field
from difflib import unified_diff
from pathlib import Path

from nothing.editor import ConcurrentEditError, Project


@dataclass(frozen=True)
class Revision:
    project: Path
    key: str
    path: Path
    data: bytes = field(repr=False)

    @classmethod
    def read(cls, entry, key=None):
        project = Project.open(entry)
        if key is None:
            key, = project.scenes
        scene = project.scene(key)
        return cls(project.entry, key, scene.path, scene.source.encode())

    def reopen(self):
        scene = Project.open(self.project).scene(self.key)
        if scene.path != self.path or scene.source.encode() != self.data:
            raise ConcurrentEditError(f"Reopen {self.key} and review the new source")
        return scene

    def propose(self, data):
        if type(data) is not bytes:
            raise TypeError("Expected immutable scene bytes")
        return Proposal(self, data)


@dataclass(frozen=True)
class Proposal:
    before: Revision
    data: bytes = field(repr=False)

    def diff(self):
        return "".join(unified_diff(
            self.before.data.decode().splitlines(True), self.data.decode().splitlines(True),
            fromfile=self.before.key, tofile=self.before.key, n=0))

    def _pending(self):
        scene = self.before.reopen()
        scene.source = self.data.decode()
        return scene

    def check(self):
        self._pending().validate()

    def save(self):
        # Reopen even after check(). Scene.write also compares under the writer
        # lock and validates the complete replacement in the owning project.
        return self._pending().write()
