"""Airmail envelope, paper, and cancellation stamp. Original artwork, CC0."""

from random import Random

import nothing as n

from _keyhole_art import FPS, line, oval, paint, star


IVORY, RED, BLUE = "#FFF3D8FF", "#D64B34FF", "#234E73FF"


def paper():
    scene = n.Scene(1600, 960, fps=FPS, background=IVORY)
    for x, y, turn, n_stripes in [(0, 0, 0, 20), (1600, 960, 180, 20),
                                   (0, 960, -90, 12), (1600, 0, 90, 12)]:
        edge = scene.group(at=(x, y), rotation=turn)
        for i in range(n_stripes):
            paint(edge.group(at=(i*80, 0)), "M26 0 L74 0 L48 34 L0 34Z",
                  RED if i%2 else BLUE)
    for w, h, color in [(1516, 876, "#D7B980FF"), (1512, 872, IVORY)]:
        scene.rect(at=(800, 480), width=w, height=h, fill=color)
    for y in range(72, 890, 26):
        line(scene, f"M800 {y} L800 {y+10}", 4, "#BE986C80")
    # The folding seam and a pair of hand-ruled frames.
    for x in (440, 1160):
        for size, color in [(678, BLUE), (674, IVORY), (660, BLUE), (656, IVORY)]:
            scene.rect(at=(x, 480), width=size, height=size, radius=6, fill=color)
        for side in (-1, 1):
            for j in range(3):
                d = (132-41*j)*side
                star(scene, x+d, 95, (4, 6, 10)[j], RED)
                star(scene, x+d, 866, (4, 6, 10)[j], BLUE)
            for j in (-1, 1):
                scene.circle(at=(x+314*side, 480+314*j), r=5, fill=BLUE)
        # Sunrise at one end of the trip, a moon at the other.
        icon = scene.group(at=(x, 95))
        if x == 440:
            for j in range(12):
                line(icon.group(rotation=j*30), "M0 -26 L0 -32", 4, RED)
            icon.circle(at=(0, 0), r=19, fill=RED)
        else:
            paint(icon, "M10 -24 Q-6 6 25 7 C7 44 -47 14 -19 -17 Q-9 -27 10 -24Z", BLUE)
            star(icon, 19, -14, 9, RED)
        for j in range(3):
            line(scene.group(at=(x, 852+12*j)), "M-60 0 Q-45 -10 -30 0 Q-15 10 0 0 "
                 "Q15 -10 30 0 Q45 10 60 0", 4, BLUE)
    rng = Random(40)
    for _ in range(280):
        oval(scene, rng.randrange(1600), rng.randrange(960), 1.3, .9, "#58350F30")
    return scene.freeze()


def postmark():
    scene = n.Scene(1600, 960, fps=FPS)
    seal = scene.group(at=(801, 765), rotation=-13, opacity=.97)
    seal.circle(at=(0, 0), r=83, fill=IVORY)
    for r, width in [(92, 6), (81, 2), (58, 4)]:
        ring = seal.group(scale=(r, r))
        line(ring, "M0 -1 C.552 -1 1 -.552 1 0 C1 .552 .552 1 0 1 "
             "C-.552 1 -1 .552 -1 0 C-1 -.552 -.552 -1 0 -1Z", width/r, BLUE)
    for i in range(18):
        mark = seal.group(rotation=i*20)
        if i%3:
            mark.circle(at=(0, 69), r=3, fill=BLUE)
        else:
            star(mark, 0, 69, 9, BLUE)
    line(seal, "M0 -16 L0 31", 6, BLUE)
    line(seal, "M-16 -5 L16 -5", 6, BLUE)
    line(seal, "M-34 4 Q-32 20 0 36 Q32 20 34 4", 6, BLUE)
    for side in (-1, 1):
        paint(seal.group(scale=(side, 1)), "M36 -3 L18 11 L39 18Z", BLUE)
    line(seal, "M0 -36 C13 -36 13 -16 0 -16 C-13 -16 -13 -36 0 -36Z", 5, BLUE)
    return scene.freeze()
