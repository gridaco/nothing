"""Miso in the photo booth. Try --delay 6 to catch the open eyes."""

from argparse import ArgumentParser
from pathlib import Path

import _booth_art as art


def take(*, delay=0):
    scene, head, ears, eyes, squint = art.portrait()
    blink = scene.action("blink", duration=12)
    blink.linear(head.y, [(0, 0), (3, 21), (6, 18), (9, -7), (12, 0)])
    for ear, angle in zip(ears, (-15, 15)):
        blink.linear(ear.rotation, [(0, 0), (4, angle), (8, -angle/2), (12, 0)])
    blink.linear(eyes.scale_y, [(0, 1), (2, .16), (6, .16), (8, 1.12), (12, 1)])
    blink.hold(eyes.opacity, [(0, 1), (2, 0), (7, 1), (12, 1)])
    blink.hold(squint.opacity, [(0, 0), (2, 1), (7, 0), (12, 0)])

    blink.play(start=18, rate=2)
    second = blink.play(start=66)
    second.start += delay
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--delay", type=int, default=0, help="frames to delay the second blink")
    parser.add_argument("--sound", action="store_true", help="add shutter and paper sounds")
    args = parser.parse_args()
    art.save(args.folder, take(delay=args.delay), sound=args.sound)
