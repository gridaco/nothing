"""One lap in two seconds. Try SPIN, then SWIRL. Original vector artwork, CC0."""

from argparse import ArgumentParser
import os
from pathlib import Path
from shutil import which

import nothing as n
from nothing.typography import measure


def drawing(name, *, executable=None):
    paper, ink, groove, label = "#FFF3CDFF", "#17202AFF", "#34414AFF", "#FF6441FF"
    scene = n.Scene(384, 384, fps=24, background=paper)
    disc = scene.group(at=(192, 192))
    for r, color in [(180, ink), (172, groove), (170, ink), (164, groove), (162, ink),
                     (107, groove), (105, ink), (95, paper), (92, label), (10, ink), (6, paper)]:
        disc.circle(at=(0, 0), r=r, fill=color)
    disc.text("SIDE A", at=(0, -28), font="Arial", size=29, weight=700, anchor="middle", fill=ink)
    disc.text("STEREO", at=(0, 47), font="Arial", size=18, weight=700, anchor="middle", fill=ink)
    for x in (-50, 50):
        disc.rect(at=(x, 0), width=58, height=3, fill=ink)

    # A closed path starts at noon. Center the name across the seam.
    rim = disc.path("M0 -120 C66 -120 120 -66 120 0 C120 66 66 120 0 120 "
                    "C-66 120 -120 66 -120 0 C-120 -66 -66 -120 0 -120 Z")
    executable = executable or os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or "n4"
    line = measure(name, font="Arial", size=45, weight=700, executable=executable)
    for part in line.follow(rim, start=-.125, end=.125, fill=paper):
        part.group.along.linear([(0, part.along), (48, part.along + 1)], fill="freeze")
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--name", default="SPIN")
    parser.add_argument("--nothing", "--n4", help="path to the native Nothing CLI")
    args = parser.parse_args()
    picture = drawing(args.name, executable=args.nothing)
    with args.file.open("xb") as target:
        target.write(picture.ncf())
