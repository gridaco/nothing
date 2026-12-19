"""Check saved guide outputs independently, then open or render them when requested."""

import argparse
import json
import os
from pathlib import Path
import re
from runpy import run_path
from xml.etree import ElementTree as ET


HERE = Path(__file__).resolve().parent


def observations(path, frames, columns):
    rows = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(rows, list) or len(rows) != len(frames):
        raise ValueError(f"{path}: expected one observation for each frame {list(frames)}")
    for row, frame in zip(rows, frames, strict=True):
        if not isinstance(row, dict) or tuple(row) != columns:
            raise ValueError(f"{path}: expected columns {columns} at frame {frame}")
        address = row[columns[0]]
        if type(address) is not int or address != frame:
            raise ValueError(f"{path}: expected frame {frame}, got {address}")
    return rows


def verify(name: str, expected: Path, *folders: Path) -> None:
    """Each case returns named paths to open and controls to apply to those same paths."""
    # Load only a sibling script. Keep the output folders and cwd off sys.path.
    path = HERE / f"{name}.py"
    if not re.fullmatch(r"[a-z][a-z0-9_]*", name) or not path.is_file() or path.is_symlink():
        raise ValueError(f"Unknown example verifier: {name}")
    case = run_path(str(path))
    writers = case["WRITERS"]
    if len(folders) != len(writers):
        raise ValueError(f"{name}: expected output folders for {', '.join(writers)}")
    rows = observations(expected, case["FRAMES"], case["COLUMNS"])
    playback = None
    if os.getenv("NOTHING_BIN") or os.getenv("N4_BIN"):
        playback = run_path(str(HERE.parent / "python/harness/playback.py"))
    pictures = os.getenv("SDK_PICTURES") == "1"
    if pictures and not playback:
        raise ValueError("SDK_PICTURES=1 requires NOTHING_BIN")

    def sample(entry, frames, *, seek=None):
        if seek is None:
            return playback["sample"](entry, frames)
        *images, repeat = playback["sample"](entry, [*frames, seek])
        if repeat != images[frames.index(seek)]:
            raise ValueError(f"{entry.name} frame {seek} changed on the backward seek")
        return tuple(images)

    errors = []
    for writer, folder in zip(writers, folders, strict=True):
        try:
            entries = case["check"](folder, rows)
            if not entries:
                raise ValueError(f"{name} returned no entry points")
            if playback:
                for entry in entries.values():
                    opened = playback["check"](entry)
                    if opened.returncode:
                        raise ValueError(f"{entry.name}: {opened.stderr.decode(errors='replace')}")
                if pictures:
                    case["pictures"](entries, rows, sample)
        except (OSError, ET.ParseError, ValueError, KeyError, ZeroDivisionError, RuntimeError, AssertionError) as exc:
            errors.extend(f"{writer}: {line}" for line in str(exc).splitlines() or [type(exc).__name__])
    if errors:
        raise ValueError("\n".join(errors))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("verifier")
    parser.add_argument("expected", type=Path)
    parser.add_argument("outputs", type=Path, nargs="+")
    args = parser.parse_args()
    try:
        verify(args.verifier, args.expected, *args.outputs)
    except (OSError, ValueError, KeyError) as error:
        raise SystemExit(str(error)) from error
