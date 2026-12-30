"""Paint the scenes and films of the repository, and compare two such runs.

Shows whether another system, graphics card or build paints the same. Paint on
each, bring the folders together, then compare them. From runtime/

    python3 tools/scene-pictures.py paint target/release/nothing /tmp/here
    python3 tools/scene-pictures.py compare /tmp/here /tmp/there

`--only` takes a part of a path. Comparing needs fixtures/requirements.txt.

Contributor CI does both for macOS, Windows and Linux when it is started by
hand, and keeps the folders for a few days. It fails if two systems don't paint
the same, or refuse to paint what they could open, unless KNOWN says why. Where a
system doesn't have a font that a scene names, it takes another one, and nothing
can be said about that picture. Such scenes are counted apart.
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
# Why a system may refuse to paint something, and where the names of the pictures
# begin. A picture that looks different has no excuse.
KNOWN = {
    "only the Windows job makes the movie, and the FFmpeg there can't read that kind": [
        "runtime/fixtures/video/av-cut/",
    ],
    "an older FFmpeg doesn't tell how long the last frame of a movie is": [
        "runtime/fixtures/video/screen-capture/",
    ],
    "the models need OpenUSD": [
        "runtime/examples/afterglow/studio/",
        "runtime/examples/aperture/studio/",
        "runtime/examples/recorder/studio/",
    ],
    "the file has a mistake on purpose": [
        "ncf/conformance/attached-drawables/08-reported.nothing/",
        "ncf/conformance/attached-drawables/11-contours.nothing/",
        "ncf/conformance/attached-drawables/15-keyed-locators.nothing/",
    ],
}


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


def missing_fonts(program, name):
    """The families that a scene or film names and this system doesn't have."""
    told = subprocess.run([program, "fonts", ROOT / name], capture_output=True, encoding="utf-8", errors="replace")
    report = json.loads(told.stdout) if told.returncode == 0 else {"missingFamilies": []}
    return sorted(missing["family"] for missing in report["missingFamilies"])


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
        fonts = zip(names, pool.map(lambda name: missing_fonts(program, name), names))
        fonts = {name: families for name, families in fonts if families}
    told = {"refused": refused, "missing fonts": fonts}
    (args.folder / "told.json").write_text(json.dumps(told, indent=1), encoding="utf-8")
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

    folders = args.here, args.there
    painted = [{path.relative_to(folder).as_posix() for path in folder.rglob("*.png")} for folder in folders]
    both = sorted(painted[0] & painted[1])
    if not both:
        raise SystemExit("both have to have painted something")
    told = [json.loads((folder / "told.json").read_text(encoding="utf-8")) for folder in folders]
    said = [
        {name.removesuffix(".png"): "painted" for name in names} | one["refused"]
        for names, one in zip(painted, told)
    ]
    lacking = {name for one in told for name in one["missing fonts"]}
    with ThreadPoolExecutor() as pool:
        rows = sorted(pool.map(worst, both), reverse=True)
    other = [row for row in rows if Path(row[2]).parent.as_posix() in lacking]
    same = [row for row in rows if row not in other]
    for which, about in (other, "where one of them doesn't have a font"), (same, "with the same fonts"):
        far = sum(row[0] > CLOSE for row in which)
        print(f"{len(which)} pictures {about}: {len(which) - far} close, {far} further apart than {CLOSE} of 255")

    wrong = [(name, f"{apart:.2f} apart at {x},{y}") for apart, (x, y), name in same if apart > CLOSE]
    unopened, excused = 0, dict.fromkeys(KNOWN, 0)
    for name in sorted(said[0].keys() | said[1].keys()):
        here, there = (one.get(name, "left out") for one in said)
        if here == there == "painted":
            continue
        # Opening refuses a file with a mistake, or without something that a script
        # has to make first. Each system has its own words for a file that isn't there.
        if all(words.startswith("error [project_open_failed]") for words in (here, there)):
            unopened += 1
            continue
        why = next((why for why, begins in KNOWN.items() if name.startswith(tuple(begins))), None)
        if why:
            excused[why] += 1
        else:
            wrong.append((name, f"here {here!r}, there {there!r}"))
    print(f"{unopened} that both refuse to open")
    for why, count in excused.items():
        if count:
            print(f"{count} that aren't painted, because {why}")
    for name, words in wrong:
        print(f"{name}: {words}")
    if wrong:
        raise SystemExit(f"{len(wrong)} aren't as they should be, and KNOWN doesn't say why")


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
    command.set_defaults(run=compare)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
