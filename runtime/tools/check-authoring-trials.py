"""Replay the predictions made by two readers before they saw a render."""
import argparse
from math import cos, radians, sin
from pathlib import Path
from shutil import copytree
from subprocess import check_output, run
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "docs/authoring-trials"
MEDIA = ROOT / "docs/media/trials"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def pictures(args, source, frames, width, height, out):
    run([args.binary, "render", source, "--strict", "--frames", ",".join(map(str, frames)),
         "--out", out], check=True)
    data = check_output(["ffmpeg", "-v", "error", "-pattern_type", "glob", "-i",
                         str(out / "*.png"), "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    stride = width * height * 3
    require(len(data) == stride * len(frames), "missing frames or wrong viewport")
    return {frame: data[i*stride:(i+1)*stride] for i, frame in enumerate(frames)}


def poster(out, frame, name, expected, write):
    path = MEDIA / (name + ".webp")
    if write:
        path.parent.mkdir(exist_ok=True)
        png, = out.glob(f"*-f{frame:04}.png")
        run(["cwebp", "-quiet", "-lossless", png, "-o", path], check=True)
    actual = check_output(["ffmpeg", "-v", "error", "-i", path,
                           "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    require(actual == expected, f"{name} preview differs from frame {frame}")


def takes(args, work, name, file, old, new, frames, size, frame):
    copytree(SOURCE, work / "edit")
    changed = work / "edit" / file
    original = changed.read_text()
    require(original.count(old) == 1, f"{file}: expected a unique edit")
    changed.write_text(original.replace(old, new))
    paths = [SOURCE / name, work / "edit" / name]
    for source in paths:
        check_output([args.binary, "check", source])
    if not args.render and not args.previews:
        return
    before, after = (pictures(args, path, frames, *size, work / str(i))
                     for i, path in enumerate(paths))
    poster(work / "0", frame, Path(name).stem, before[frame], args.previews)
    return before, after


def check_owls(scene):
    before, after = scene
    different = {f for f in before if before[f] != after[f]}
    expected = {f for start, end in [(3, 11), (13, 21), (27, 31), (33, 37)]
                for f in range(start, end+1)}
    require(different == expected, f"unexpected owl frames: {different ^ expected}")
    for f, image in before.items():
        for row in range(320):
            left = slice(row*672*3, (row*672 + 336)*3)
            require(image[left] == after[f][left], f"left owl changed at {f}")
    # Sample the cream face above the narrow line of the closed eyelid.
    for take, lift in [(before, 64), (after, 48)]:
        for y, color in [(151, "FFF1D1"), (159, "312236")]:
            i = ((y - lift)*672 + 336 + 135)*3
            require(take[14][i:i+3] == bytes.fromhex(color), "right eye did not close")
    print("Moonrise: 28 predicted frame differences, all on the right, blink retained")


def check_tail(scene):
    before, after = scene
    require(before[6] == after[12] == before[18], "half bend moved")
    require(before[0] == after[0] == before[24] == after[24], "rest pose moved")
    for take, degrees in [(before, 80), (after, 40)]:
        for f, image in take.items():
            angle = radians(-degrees * min(f, 24-f)/12)
            x = round(342 + 84*cos(angle))
            y = round(276 + 84*sin(angle))
            i = (y*512 + x)*3
            require(image[i:i+3] == bytes.fromhex("FFE3A1"), f"star missed at {f}")
            for row in range(400):
                face = slice(row*512*3, (row*512 + 300)*3)
                require(image[face] == before[0][face], f"face or base moved at {f}")
    print("Glowtip: fixed face and base, star follows both arcs, halfway and peak match")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT/"target/debug/nothing")
    parser.add_argument("--render", action="store_true", help="verify rendered frames on Metal")
    parser.add_argument("--previews", action="store_true", help="regenerate lossless posters and check")
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        temp = Path(directory)
        owls = takes(args, temp/"owls", "moonrise", "moonrise/moonrise.nothing",
                     "hop.delay=4f", "hop.delay=0f", range(48), (672, 320), 14)
        tail = takes(args, temp/"tail", "glowtip.nothing", "glowtip.nothing",
                     'value="-80"', 'value="-40"', range(25), (512, 400), 12)
        if owls and tail:
            check_owls(owls)
            check_tail(tail)
    print("Both character projects and their edits passed.")


if __name__ == "__main__":
    main()
