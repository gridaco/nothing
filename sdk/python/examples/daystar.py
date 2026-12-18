"""Daystar Espresso. Try --early to draw more of the curl by the two-second cue."""

from argparse import ArgumentParser
from pathlib import Path

import nothing as n
from nothing.animation import Spline, seconds
from _short import save_scene


def espresso():
    cream, copper, coffee = "#FFF0D1FF", "#F78A52FF", "#45251FFF"
    star = "M0 -23 Q3 -3 20 0 Q3 3 0 23 Q-3 3 -20 0 Q-3 -3 0 -23 Z"
    scene = n.Scene(1280, 720, fps=24, background="#103C35FF")

    # A porcelain cup settles onto the saucer.
    table = scene.group(name="saucer", at=(624, 530))
    table.ellipse(at=(0, 9), rx=202, ry=30, fill=copper)
    table.ellipse(at=(0, 0), rx=204, ry=28, fill=cream)
    shade = table.ellipse(at=(0, 0), rx=110, ry=15, fill="#EAB77EFF")
    shade.rx.animate([(0, 54), (12, 110)], ease=Spline(.4, 0, .75, 1), fill="freeze")

    cup = scene.group(name="espresso", at=(624, 370))
    cup.y.animate([(0, 324), (12, 370)], ease=Spline(.5, 0, .7, 1), fill="freeze")
    cup.path("M126 27 C220 -10 214 95 110 97").stroke(cream, width=24)
    cup.ellipse(at=(0, 154), rx=70, ry=12, fill=cream)
    cup.path("M-138 0 C-134 91 -87 152 0 152 C87 152 134 91 138 0 Z", fill=cream)
    cup.ellipse(at=(0, 0), rx=138, ry=29, fill=cream)
    cup.ellipse(at=(0, 0), rx=122, ry=20, fill=copper)
    cup.ellipse(at=(0, 3), rx=117, ry=17, fill=coffee)
    cup.group(at=(0, 83)).path(star, fill=copper)

    # The rising curl picks up speed through the loop and slows at the tip.
    curl = cup.path("M-5 -51 C-107 -136 53 -188 58 -123 "
                    "C62 -67 -53 -93 -43 -168 C-39 -194 -12 -213 9 -224")
    steam = curl.stroke(cream, width=13, cap="round", end=0)
    reveal = steam.end.animate(
        [(12, 0), (seconds(2), .5), (84, 1)],
        ease=[Spline(.4, 0, .7, .55), Spline(.3, .45, .6, 1)], fill="freeze",
    )
    spark = cup.group(name="daystar", at=(39, -241), opacity=0)
    spark.path(star, fill=copper)
    spark.opacity.linear([(80, 0), (88, 1)], fill="freeze")
    spark.rotation.animate([(80, -45), (90, 0)], ease=Spline(.2, .7, .3, 1), fill="freeze")
    return scene, reveal


def take(*, early=False):
    scene, reveal = espresso()
    if early:
        reveal.set_key(at=seconds(2), value=.85)
    return scene.freeze()


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--early", action="store_true")
    args = parser.parse_args()
    save_scene(args.folder, take(early=args.early))
