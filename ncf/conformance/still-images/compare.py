"""Compare every pixel from both still-image readers, retaining frames and native render receipts."""

import argparse
from pathlib import Path
from subprocess import run
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from check_shape_keys import HERE, read_png, variants


def compare(preview, native):
    left, right = (read_png(path.read_bytes()) for path in (preview, native))
    if (len(left), len(left[0])) != (len(right), len(right[0])):
        raise ValueError(f"{preview.name}: output sizes differ")
    changed = peak = 0
    for y, rows in enumerate(zip(left, right)):
        for x, (a, b) in enumerate(zip(*rows)):
            delta = max(abs(v - w) for v, w in zip(a, b))
            if delta > 1:
                raise ValueError(f"{preview.name} ({x}, {y}): preview {a}, Nothing {b}")
            changed += delta != 0
            peak = max(peak, delta)
    print(f"{preview.name}: {changed}/{len(left)*len(left[0])} pixels differ, maximum {peak}/255")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("preview", type=Path)
    parser.add_argument("nothing", type=Path, help="path to the Nothing CLI")
    parser.add_argument("output", type=Path, help="new directory for review images")
    args = parser.parse_args()
    args.output.mkdir(parents=True)
    for scene in sorted((HERE / "still-images").glob("*.nothing")):
        source, cases = variants(scene)
        frames = sorted(cases[(source, ())]["frames"])
        native = args.output / scene.stem
        run([args.nothing, "render", "--strict", scene, "--frames", ",".join(map(str, frames)),
             "--out", native], check=True)
        for index, frame in enumerate(frames):
            preview = args.output / f"{scene.stem}-f{frame:04}.png"
            run([args.preview, scene, "--png", "--frame", str(frame), "-o", preview], check=True)
            compare(preview, native / f"{index:03}-f{frame:04}.png")


if __name__ == "__main__":
    main()
