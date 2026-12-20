"""Command lookup shared by the authoring SDK's native adapters."""

import os
import shutil


def _cli_override() -> str | None:
    return os.environ.get("NOTHING_BIN") or None


def _cli(executable: str | os.PathLike[str] | None = None) -> str | os.PathLike[str]:
    if executable is not None:
        return executable
    return _cli_override() or shutil.which("nothing") or "nothing"
