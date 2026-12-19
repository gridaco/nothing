"""Check the runnable character lesson. From runtime/ after building the CLI

    python3 tools/check-character-guide.py
    python3 tools/check-character-guide.py --render
    python3 tools/check-character-guide.py --previews check
    python3 tools/check-character-guide.py --previews write

Rendering needs Metal. Checking previews needs dwebp. Writing also needs cwebp.
"""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

RUNTIME = Path(__file__).resolve().parents[1]
DOC = RUNTIME / "docs/character-motion.md"
PREVIEWS = DOC.parent / "media/pip"
FRAMES = [0, 12, 18, 20, 32, 38]


def check(binary, root, render, previews):
    lesson = DOC.read_text()
    files = ["pip.nothing", "duet.nothing", "composition.timeline"]
    snippets = re.findall(r"^```(?:xml|text)\n([\s\S]*?)^```$", lesson, re.M)
    if len(snippets) != len(files):
        raise ValueError("Expected two scenes and one timeline")
    for name, source in zip(files, snippets):
        (root / name).write_text(source)
    duet = root / "duet.nothing"
    before = duet.read_text()
    if before.count("tilt.delay=6f") != 1:
        raise ValueError("The right placement needs a six-frame delay")

    def cli(*args):
        return subprocess.check_output([binary, *args], cwd=root)

    cli("check", "pip.nothing")
    cli("check", ".")
    if json.loads(cli("inspect", "."))["duration"] != 48:
        raise ValueError("Expected 48 frames")
    duet.write_text(before.replace("tilt.delay=6f", "tilt.delay=0f"))
    cli("check", ".")
    print("Standalone Pip, two placements and the synchronization edit passed")
    if not (render or previews):
        return

    sys.dont_write_bytecode = True
    sys.path.insert(0, str(RUNTIME.parent / "ncf/conformance"))
    from check_shape_keys import read_png

    def frames(folder):
        cli("render", ".", "--frames", ",".join(map(str, FRAMES)), "--out", folder)
        receipt = json.loads((root / folder / "receipt.json").read_text())
        if len(receipt["frames"]) != len(FRAMES):
            raise ValueError(f"Missing {folder} frames")
        return [root / folder / row["file"] for row in receipt["frames"]]

    edited = frames("after")
    duet.write_text(before)
    original = frames("before")
    for f, first, second in zip(FRAMES, original, edited):
        a, b = read_png(first.read_bytes()), read_png(second.read_bytes())
        if any(row[:280] != changed[:280] for row, changed in zip(a, b)):
            raise ValueError(f"Left copy changed at frame {f}")
        if (a == b) != (f == 0):
            raise ValueError(f"Unexpected right copy at frame {f}")
        synced = all(row[:280] == row[280:] for row in b)
        if synced == (f == 18):
            raise ValueError(f"Only the blink should differ after synchronization at {f}")
        if previews and f in (12, 18):
            path = PREVIEWS / f"{f}.webp"
            if previews == "write":
                PREVIEWS.mkdir(parents=True, exist_ok=True)
                subprocess.run(["cwebp", "-quiet", "-lossless", "-exact", first, "-o", path],
                               check=True)
            decoded = root / "decoded.png"
            subprocess.run(["dwebp", "-quiet", path, "-o", decoded], check=True)
            if read_png(decoded.read_bytes()) != a:
                raise ValueError(f"Preview differs from the Nothing renderer at frame {f}")
    print("Both copies matched the expected changes across six frame pairs")
    if previews:
        print("Both decoded WebPs match the Nothing renderer")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path,
                        default=os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or RUNTIME / "target/debug/nothing")
    parser.add_argument("--render", action="store_true", help="Compare before and after on Metal")
    parser.add_argument("--previews", nargs="?", choices=["check", "write"], const="check",
                        help="Also check or regenerate the two lossless previews")
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        check(args.binary.resolve(), Path(directory), args.render, args.previews)
