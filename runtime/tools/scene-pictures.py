"""Paint the scenes and films of the repository, and compare two such runs.

Shows whether another system, graphics card or build paints the same. Paint on
each, bring the folders together, then compare them. From runtime/

    python3 tools/scene-pictures.py paint target/release/nothing /tmp/here
    python3 tools/scene-pictures.py compare /tmp/here /tmp/there

`--only` takes a part of a path. Comparing needs fixtures/requirements.txt.

Contributor CI does both for macOS, Windows and Linux when it is started by
hand, and keeps the folders for a few days. Text in a font that a system
brings itself looks different on the next one.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
# Two pictures are the same if no patch of so many pixels a side is off by more
# on average, of 255. Cards round differently, so single pixels say little.
PATCH, CLOSE = 12, 6


def frames(path):
    """The start of a scene and a moment in it, or seven moments of a film."""
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".timeline":
        end = max(map(int, re.findall(r"^\[\d+,\s*(\d+)\)", text, re.M)), default=1)
        return sorted({end * eighth // 8 for eighth in range(1, 8)})
    rate = re.search(r'<scene[^>]*\bframe-rate="([\d.]+)"', text)
    rate = float(rate[1]) if rate else 24
    times = re.findall(r'\b(?:at|begin|dur|end|time|t)="([\d.]+)(ms|s|f)"', text)
    scale = {"ms": rate / 1000, "s": rate, "f": 1}
    last = max((float(number) * scale[unit] for number, unit in times), default=0)
    return sorted({0, int(min(last, 1e5) / 2)})


def paint(args):
    program = shutil.which(args.program)
    if not program:
        raise SystemExit(f"{args.program} isn't a program")
    tracked = subprocess.run(["git", "ls-files", "-z", "*.nothing", "*.timeline"], cwd=ROOT, check=True,
                             capture_output=True, encoding="utf-8").stdout.split("\0")
    args.folder.mkdir(parents=True)

    def one(name, wanted):
        with TemporaryDirectory() as folder:
            out = Path(folder, "out")
            command = [program, "render", ROOT / name, "--allow-shaders", "--out", out,
                       "--frames", ",".join(map(str, wanted))]
            told = subprocess.run(command, capture_output=True, encoding="utf-8", errors="replace")
            if told.returncode:
                if len(wanted) > 1:
                    # One frame can be refused without the others.
                    return [refusal for frame in wanted for refusal in one(name, [frame])]
                words = told.stderr.replace(str(ROOT), "").replace("\\", "/").strip()
                return [(f"{name}/{wanted[0]}", words)]
            pictures = sorted(out.rglob("*.png"))
            if len(pictures) != len(wanted):
                raise SystemExit(f"{name}: {len(pictures)} pictures of {len(wanted)}")
            (args.folder / name).mkdir(parents=True, exist_ok=True)
            for frame, picture in zip(wanted, pictures):
                shutil.move(picture, args.folder / name / f"{frame}.png")
        return []

    names = [name for name in tracked if name and args.only in name]
    with ThreadPoolExecutor(os.cpu_count() // 2 or 1) as pool:
        refused = pool.map(lambda name: one(name, frames(ROOT / name)), names)
        refused = dict(refusal for refusals in refused for refusal in refusals)
    (args.folder / "refused.json").write_text(json.dumps(refused, indent=1), encoding="utf-8")
    painted = sum(1 for _ in args.folder.rglob("*.png"))
    print(f"{len(names)} scenes and films: {painted} pictures, {len(refused)} refused")


def compare(args):
    import numpy as np
    from PIL import Image

    def pixels(path):
        """What one sees of it over black."""
        image = np.asarray(Image.open(path).convert("RGBA")).astype(float)
        return np.dstack([image[..., :3] * image[..., 3:] / 255, image[..., 3]])

    def worst(name):
        a, b = pixels(args.here / name), pixels(args.there / name)
        if a.shape != b.shape:
            return 255.0, (0, 0), name
        height, width = a.shape[:2]
        apart = np.pad(a - b, ((0, -height % PATCH), (0, -width % PATCH), (0, 0)))
        patches = apart.reshape(apart.shape[0] // PATCH, PATCH, -1, PATCH, 4).mean((1, 3))
        patches = np.abs(patches).max(-1)
        y, x = np.unravel_index(patches.argmax(), patches.shape)
        return float(patches[y, x]), (int(x) * PATCH, int(y) * PATCH), name

    here, there = ({path.relative_to(folder).as_posix() for path in folder.rglob("*.png")}
                   for folder in (args.here, args.there))
    with ThreadPoolExecutor() as pool:
        rows = sorted(pool.map(worst, sorted(here & there)), reverse=True)
    far = [row for row in rows if row[0] > CLOSE]
    print(f"{len(rows)} pictures: {len(rows) - len(far)} close, {len(far)} further apart than {CLOSE} of 255")
    for apart, (x, y), name in rows[:max(args.most, 0)]:
        print(f"{apart:7.2f} at {x},{y}  {name}")
    told = [json.loads((folder / "refused.json").read_text(encoding="utf-8"))
            for folder in (args.here, args.there)]
    for name in sorted(told[0].keys() | told[1].keys()):
        words = [refused.get(name, "painted") for refused in told]
        if words[0] != words[1]:
            print(f"{name}: here {words[0]!r}, there {words[1]!r}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    command = commands.add_parser("paint")
    command.add_argument("program")
    command.add_argument("folder", type=Path, help="a new one")
    command.add_argument("--only", default="", help="a part of the path")
    command.set_defaults(run=paint)
    command = commands.add_parser("compare")
    command.add_argument("here", type=Path)
    command.add_argument("there", type=Path)
    command.add_argument("--most", type=int, default=20, help="so many rows, the worst first")
    command.set_defaults(run=compare)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
