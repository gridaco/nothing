"""BLOOM. Replace the name of a flower market with --name BLOSSOM."""

from argparse import ArgumentParser
import os
from pathlib import Path
from shutil import which

from nothing.typography import measure

import _bloom_art as art


def opening(name):
    scene = art.garden()
    sx = 1780 / name.advance
    bed = scene.group(at=(960, 750), scale=(sx, 3.32))
    letters = name.draw(bed, at=(0, 0), fill=art.PINE, anchor="middle")
    for i, letter in enumerate(letters):
        t = 1 + 5 * i
        letter.group.scale_y.linear(
            [(t, 1), (t+8, .25), (t+16, 1.15), (t+22, .92), (t+29, 1)],
            fill="freeze",
        )

    # Both O's blossom. Push through the yellow center of the first.
    left, right = [960 + sx * p.x for p in letters if p.text == "O"]
    art.blossoms(scene, left, right, sx)
    return scene.freeze()


def glide(group, a, direction):
    group.along.linear([
        (0, a + direction*.24), (12, a + direction*.11),
        (29, a + direction*.035), (62, a), (96, a - direction*.025),
        (113, a - direction*.07), (137, a - direction*.24),
    ], fill="freeze")


def wave(executable):
    scene = art.stage(art.SUN)
    for copy, y, direction in [("FLOWER", 310, 1), ("MARKET", 770, -1)]:
        line = measure(copy, font=art.SANS, weight=900, size=404, executable=executable)
        row = scene.group(at=(0, y))
        # Carry the two rows offscreen between the yellow match cuts.
        row.x.linear([(0, 1150*direction), (6, 240*direction), (10, 0),
                      (126, 0), (131, -240*direction), (137, -1150*direction)], fill="freeze")
        curve = row.path("M-1100 -180 Q-550 -230 0 0 "
                         "C680 285 1240 -285 1920 0 Q2470 230 3020 180")
        for letter in line.follow(curve, start=.31, end=.69, fill=art.RED):
            # Center the capitals on the tangent through the bend.
            letter.group.y.hold([(0, 144), (137, 144)], fill="freeze")
            glide(letter.group, letter.along, direction)
        for position in (.255, .745):
            stop = curve.attach(along=position)
            glide(stop, position, direction)
            head = art.flower(stop.group(scale=(1.32, 1.32)), (0, 0), art.PINE, art.PINK)
            head.rotation.linear([(0, 0), (137, -270*direction)], fill="freeze")
    return scene.freeze()


def poster(name, executable):
    scene = art.stage(art.PINE)
    rim = art.wheel(scene)

    def spin(group, a):
        group.along.linear([(0, a-.4), (31, a-.06), (80, a), (209, a+.14)], fill="freeze")

    # Keep the stems apart at the inner edge of each third of the circle.
    width = 608 / name.advance
    for start in (0, 1/3, 2/3):
        for letter in name.follow(rim, start=start, end=start+.29, fill=art.PINK):
            letter.group.scale_x.linear([(0, .35*width), (26, width)], fill="freeze")
            spin(letter.group, letter.along)
        dot = rim.attach(along=start+.31, orient="auto")
        dot.circle(at=(0, -60), r=21, fill=art.SUN)
        spin(dot, start+.31)

    # Move the details one word at a time. All keep the same baseline.
    info = scene.group(at=(2440, -47))
    info.x.linear([(55, 2440), (63, 2270), (73, 1580), (81, 1360), (92, 1395)], fill="freeze")
    title = info.group(at=(0, 500), scale=(880 / name.advance, 1.75))
    name.draw(title, at=(0, 0), anchor="middle", fill=art.PINK)
    subtitle = measure("FLOWER MARKET", font=art.SANS, weight=900,
                       size=125, executable=executable)
    words = subtitle.draw(info, at=(0, 660), anchor="middle", by="word", fill=art.PINK)
    for i, word in enumerate(words):
        t = 77 + i*6
        word.group.scale_y.linear([(0, 0), (t, 0), (t+9, 1.15), (t+15, 1)], fill="freeze")
    art.invitation(info)
    return scene.freeze()


def build(folder, name="BLOOM", *, executable=None):
    if name.count("O") != 2:
        raise ValueError("the flowers need two uppercase O's")
    executable = executable or os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or "n4"
    title = measure(name, font="Georgia", weight=700, size=180, executable=executable)
    art.save(folder, opening(title), wave(executable), poster(title, executable))


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--name", default="BLOOM")
    parser.add_argument("--nothing", "--n4", help="path to the native Nothing CLI")
    args = parser.parse_args()
    build(args.folder, args.name, executable=args.nothing)
