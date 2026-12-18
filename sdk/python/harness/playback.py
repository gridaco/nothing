"""Invoke the installed readers on a saved case. Keep admission distinct from sampling."""

import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def check(path):
    return subprocess.run([os.environ["N4_BIN"], "check", path], capture_output=True)


def sample(path, frames):
    """Strict N4 picture batch, including repeated requests in caller order."""
    with TemporaryDirectory() as tmp:
        out = Path(tmp) / "frames"
        result = subprocess.run(
            [
                os.environ["N4_BIN"],
                "render",
                path,
                "--strict",
                "--frames",
                ",".join(map(str, frames)),
                "--out",
                out,
            ],
            capture_output=True,
        )
        if result.returncode:
            raise RuntimeError(
                f"N4 render exited {result.returncode}: {result.stderr.decode(errors='replace')}"
            )
        receipt = json.loads((out / "receipt.json").read_bytes())
        names = [f"{i:03}-f{f:04}.png" for i, f in enumerate(frames)]
        if [item["file"] for item in receipt["frames"]] != names:
            raise AssertionError("N4 did not return the requested frame order")
        return tuple((out / name).read_bytes() for name in names)


def preview(path, frame):
    return subprocess.run(
        [os.environ["NCF_PREVIEW_BIN"], path, "--png", "--frame", str(frame), "-o", "-"],
        capture_output=True,
    )
