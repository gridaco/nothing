#!/usr/bin/env python3
"""Name a movie or a sound in the row that places it.

    python3 format/migrations/convert-media-rows.py FOLDER [FOLDER ...]

A row used to place media through a one-line detail, such as `score.json`
holding `{"source":"assets/pings.wav","source_in_sample":256000}`. A row now
names the file itself and says where it starts in frames:

    [128,192) A1 assets/pings.wav in 128

This rewrites every `composition.timeline` under the folders in place, changing only
the rows it converts, and removes a detail once no row uses it. It leaves a row
alone, and says so, where the detail holds more than a source and its starting
point: layers, cameras, or a sound level other than one. Those details still
open. Run it once on a film made before the change.
"""
from __future__ import annotations

import json
import os
import pathlib
import re
import sys

INDEX = "composition.timeline"
SAMPLE_RATE = 48_000
ROW = re.compile(r"^(?P<head>\s*\[\d+,\d+\)\s+(?P<track>\S+)\s+)(?P<name>[A-Za-z0-9_\-./]+)(?P<rest>.*)$")
IN = re.compile(r"^(\s+in\s+)(\d+)(.*)$", re.S)


def frames_of(samples: int, rate: tuple[int, int]) -> int | None:
    """The frame whose boundary is `samples` on the mix clock, where there is one."""
    numerator, denominator = rate
    frames = round(samples * numerator / (SAMPLE_RATE * denominator))
    boundary = (frames * denominator * SAMPLE_RATE + numerator // 2) // numerator
    return frames if boundary == samples else None


def start_of(detail: dict, track: str, rate: tuple[int, int]) -> tuple[str, int] | str:
    """The source and the frame it starts at, or why the detail stays."""
    allowed = {"source", "source_in", "source_in_sample", "gain"}
    extra = sorted(set(detail) - allowed)
    if "source" not in detail or extra:
        return "it holds " + (", ".join(extra) or "no source")
    if detail.get("gain", 1) != 1:
        return "its sound level is not one, and a row has no level yet"
    if track.startswith("A"):
        if "source_in" in detail:
            return "a sound starts at source_in_sample"
        frames = frames_of(int(detail.get("source_in_sample", 0)), rate)
        if frames is None:
            return "its starting sample is not on a frame"
        return detail["source"], frames
    if "source_in_sample" in detail:
        return "a movie starts at source_in"
    return detail["source"], int(detail.get("source_in", 0))


def convert(index: pathlib.Path, used: set[pathlib.Path], kept: set[pathlib.Path]) -> bool:
    text = index.read_text(encoding="utf-8")
    lines = text.splitlines(keepends=True)
    header = re.match(r"composition\s+fps\s+(\d+)/(\d+)\s", lines[0]) if lines else None
    if not header:
        return False
    rate = (int(header.group(1)), int(header.group(2)))
    changed = False
    for number, line in enumerate(lines):
        body = line.rstrip("\r\n")
        code, mark, comment = body.partition("#")
        row = ROW.match(code)
        if not row or "." in row.group("name").rsplit("/", 1)[-1]:
            continue
        detail = pathlib.Path(os.path.normpath(index.parent / (row.group("name") + ".json")))
        if not detail.is_file() or detail.with_suffix(".xml").is_file():
            continue
        found = start_of(json.loads(detail.read_text(encoding="utf-8")), row.group("track"), rate)
        if isinstance(found, str):
            kept.add(detail)
            print(f"{index}:{number + 1}: kept {row.group('name')}: {found}")
            continue
        source, first = found
        target = os.path.relpath(detail.parent / source, index.parent).replace(os.sep, "/")
        if re.search(r"[\s#]", target):
            target = f'"{target}"'
        # The row's own in-point counts on from where the detail started its source.
        rest = row.group("rest")
        inpoint = IN.match(rest)
        if inpoint:
            rest = f"{inpoint.group(1)}{int(inpoint.group(2)) + first}{inpoint.group(3)}"
        elif first:
            rest = f" in {first}{rest}"
        lines[number] = f"{row.group('head')}{target}{rest}{mark}{comment}{line[len(body):]}"
        used.add(detail)
        changed = True
    if changed:
        index.write_text("".join(lines), encoding="utf-8")
        print(index)
    return changed


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    used: set[pathlib.Path] = set()
    kept: set[pathlib.Path] = set()
    for folder in sys.argv[1:]:
        root = pathlib.Path(folder)
        for index in [root] if root.is_file() else sorted(root.rglob(INDEX)):
            convert(index, used, kept)
    for detail in sorted(used - kept):
        detail.unlink()
        print(f"removed {detail}")
    if not used:
        print("nothing to convert")
    return 0


if __name__ == "__main__":
    sys.exit(main())
