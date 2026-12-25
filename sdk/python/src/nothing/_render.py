"""One strict Nothing batch for a frozen, standalone drawing."""

import json
import struct
import subprocess
import warnings
from collections.abc import Sequence
from math import ceil
from os import PathLike
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree

from ._native import _cli
from ._scene import Drawing
from ._source import _frames

_PNG_IHDR = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
_PNG_END = b"\0\0\0\0IEND\xae\x42\x60\x82"


def render(
    drawing: Drawing, *, frames: Sequence[int], executable: str | PathLike[str] | None = None
) -> tuple[bytes, ...]:
    """Render scene frames in request order, including repeats, as owned PNGs.

    Pass a nonempty ordered sequence of unsigned 32-bit integer frames,
    such as a range or UserList. Save a finite iterator as a list first.
    The batch is checked before Nothing starts. Nothing checks the drawing's duration.

    A standalone drawing runs from frame zero up to the exclusive end
    of its last placement. Without placements, the preview includes the
    last track boundary after repeats, or last play end for action tracks,
    rounded up to a frame. A still has only frame zero. An out-of-range
    request fails the whole batch. fill="freeze" holds a property's value
    without adding frames. For external assets, such as the file of a shader,
    or for a longer hold, save the drawing alongside its assets and render
    the project with the Nothing CLI.
    """
    if not isinstance(drawing, Drawing):
        raise TypeError("render requires a frozen Drawing")
    batch = _frames(frames)
    for i, frame in enumerate(batch):
        if not 0 <= frame <= 0xFFFFFFFF:
            raise ValueError(f"frames[{i}] at frame {frame} is outside the unsigned 32-bit range")

    payload = drawing.ncf()
    scene = ElementTree.fromstring(payload)
    if "width" not in scene.attrib:
        raise ValueError(
            "standalone render needs width and height. Place the drawing in a sized "
            "project or pass both to Scene"
        )
    # Match Nothing's standalone output extent. Keep the original scene units on disk.
    width, height = ceil(float(scene.attrib["width"])), ceil(float(scene.attrib["height"]))
    if not (1 <= width <= 8192 and 1 <= height <= 8192):
        raise ValueError("Nothing requires 1 to 8192 pixels per axis")

    # The script made this drawing itself, so its shaders may run.
    consent = [] if scene.find(".//shader") is None else ["--allow-shaders"]
    with TemporaryDirectory(prefix="nothing-") as directory:
        binary = _cli(executable)
        source = Path(directory) / "scene.nothing"
        output = Path(directory) / "render"
        source.write_bytes(payload)
        result = subprocess.run(
            [
                binary,
                "render",
                "--strict",
                *consent,
                source,
                "--frames",
                ",".join(map(str, batch)),
                "--out",
                output,
            ],
            stdin=subprocess.DEVNULL,
            capture_output=True,
            check=False,
        )
        detail = result.stderr.decode(errors="replace").strip()
        if result.returncode:
            raise RuntimeError(
                f"{Path(binary).name} render exited with status {result.returncode}\n{detail}"
            )
        if detail:
            warnings.warn(detail, RuntimeWarning, stacklevel=2)
        return _collect(output, batch, width, height)


def _read(path: Path) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise RuntimeError(f"native render did not deliver a regular {path.name} file")
    return path.read_bytes()


def _collect(
    output: Path, batch: tuple[int, ...], width: int, height: int
) -> tuple[bytes, ...]:
    if output.is_symlink():
        raise RuntimeError("native render returned a symlink for its output directory")
    name = "receipt.json"
    try:
        receipt = json.loads(_read(output / name))
        entries = receipt["frames"]
        painter = receipt["painter"]
        if not isinstance(entries, list) or len(entries) != len(batch):
            raise RuntimeError(f"native render expected {len(batch)} receipt entries")
        if painter not in ("cpu", "gpu"):
            raise RuntimeError("native render reported an unknown painter")

        # Use the CLI's indexed filenames, never paths supplied by the receipt.
        images = []
        header = _PNG_IHDR + struct.pack(">II5B", width, height, 8, 6, 0, 0, 0)
        for index, frame in enumerate(batch):
            name = f"{index:03}-f{frame:04}.png"
            entry = entries[index]
            actual = entry["trace"]["request"]["timeline_frame"]
            if (
                entry["file"] != name
                or type(actual) is not int
                or actual != frame
                or entry["render"]["painter"] != painter
                or entry["render"]["fidelity"] != "raster"
            ):
                raise RuntimeError(f"native render receipt mismatch for {name}")
            png = _read(output / name)
            if not (
                png.startswith(header) and b"IDAT" in png and png.endswith(_PNG_END)
            ):
                raise RuntimeError(f"native render delivered an invalid PNG for {name}")
            images.append(png)
        return tuple(images)
    except (KeyError, TypeError, ValueError, OSError) as error:
        raise RuntimeError(f"Invalid native render output for {name} ({error})") from error
