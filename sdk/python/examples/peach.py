"""A reaction sticker. Try --wink to close only one eye on the second beat."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing import paint
from nothing.animation import Spline
from _short import save_scene

INK, CREAM = "#472039FF", "#FFF5D5FF"
EASE = Spline(.42, 0, .58, 1)


def sticker(*, wink=False):
    page = n.Scene(1280, 720, fps=24, background="#FFE7EDFF")
    page.ellipse(at=(640, 606), rx=179, ry=18, fill="#F9BCCEFF")
    fruit = page.group(at=(640, 396), rotation=5)
    turn = fruit.morph("turn", min=0, max=1)
    turn.weight.animate([(0, 0), (16, 0), (38, 1), (70, 1), (96, 0)], ease=EASE)
    fruit.rotation.target(turn, -6)
    fruit.y.target(turn, 382)
    fruit.y.target(turn, 333, at=.5)

    fruit.path("M-12 -139 Q-16 -244 67 -259 Q14 -211 18 -146Z", fill=INK)
    leaf = fruit.path("M-3 -196 Q-38 -308 -165 -268 Q-124 -174 -3 -196Z", fill="#27AB77FF")
    leaf.transform(pivot=(-3, -196))
    leaf.rotation.target(turn, 9)
    flesh = paint.radial((-80, -113), 312, [(0, "#FFF296FF"), (.54, "#FFA469FF"), (1, "#FF5278FF")])
    fruit.path("M0 -156 C-124 -234 -264 -97 -206 49 Q-174 143 0 201 "
               "Q174 143 206 49 C264 -97 124 -234 0 -156Z", fill=flesh)
    fruit.path("M-159 -47 Q-151 -90 -110 -110").stroke(CREAM, width=22, cap="round")

    face = fruit.group(at=(-41, 17), rotation=-7)
    face.x.target(turn, 48)
    face.rotation.target(turn, 9)
    blink = face.morph("blink")
    blink.weight.linear([(12, 0), (14, 1), (16, 0)])
    squeeze = fruit.morph("squeeze", min=0, max=1)
    squeeze.weight.animate([(44, 0), (48, 1), (62, 1), (66, 0)], ease=EASE)
    for side in (-1, 1):
        face.ellipse(at=(105*side, 28), rx=33, ry=18, fill="#F9446266")
        eye = face.ellipse(at=(71*side, -9), rx=13, ry=28, fill=INK)
        eye.ry.target(blink, 5)
        if side == 1 or not wink:
            eye.ry.target(squeeze, 5)
            eye.rx.target(squeeze, 21)

    smile = face.path("M-26 21 Q0 57 26 21")
    smile.stroke(INK, width=12, cap="round")
    smile.d.target(squeeze, "M-36 18 Q0 81 36 18")
    heart = fruit.group(at=(262, -127), rotation=14, opacity=0)
    heart.path("M0 47 C-109 -20 -39 -69 0 -31 C39 -69 109 -20 0 47Z", fill="#FA2957FF")
    heart.opacity.target(squeeze, 1)
    heart.y.target(squeeze, -197)
    return page.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--wink", action="store_true")
    args = parser.parse_args()
    save_scene(args.folder, sticker(wink=args.wink))
