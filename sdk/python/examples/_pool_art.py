"""A doughnut and a pool float with the same silhouette at the cut."""

from math import cos, radians, sin
from random import Random

import nothing as n

WHITE = "#FFF9E7FF"
PINK = "#FC578DFF"
RED = "#FA4336FF"
AQUA = "#24CEE3FF"
BLUE = "#0772BDFF"
YELLOW = "#FFD13FFF"

# Both rings use one circular centerline. The hole shows the moving background.
RING = ("M165 0 C165 91 91 165 0 165 C-91 165 -165 91 -165 0 "
        "C-165 -91 -91 -165 0 -165 C91 -165 165 -91 165 0 Z")


def candy(g, angle, distance, turn, color):
    t = radians(angle)
    stick = g.group(at=(distance*cos(t), distance*sin(t)), rotation=turn)
    stick.rect(at=(0, 3), width=29, height=10, radius=5, fill="#AD385047")
    stick.rect(at=(0, 0), width=29, height=10, radius=5, fill=color)


def breakfast():
    page = n.Scene(1280, 720, fps=24, background="#FFD564FF")
    cloth = page.group(at=(640, 360), rotation=18)
    for i in range(-7, 8):
        for w, h, pos in [(64, 1600, (i*119, 0)), (1600, 64, (0, i*119))]:
            cloth.rect(at=pos, width=w, height=h, fill="#FF995764")
    page.circle(at=(657, 383), r=325, fill="#B4484838")
    for radius, color in [(324, WHITE), (307, "#FED694FF"), (300, WHITE)]:
        page.circle(at=(640, 360), r=radius, fill=color)

    # A little extra footage after frame 48 makes a sliding edit possible.
    page.group(at=(643, 380)).path(RING).stroke("#BC4F362E", width=162)
    cake = page.group(at=(640, 360))
    cake.rotation.linear([(0, -108), (59, 10)], fill="freeze")
    ring = cake.path(RING)
    ring.stroke("#C46B34FF", width=152)
    ring.stroke("#FBA142FF", width=144)
    icing = cake.group(at=(0, -3))
    icing.path(RING).stroke(PINK, width=115)
    for i in range(24):
        t = radians(15*i)
        r = 202 if i % 3 else 131
        icing.circle(at=(r*cos(t), r*sin(t)), r=24 + i%5, fill=PINK)
    rng = Random(2)
    colors = [WHITE, "#842A5FFF", YELLOW, AQUA]
    for i in range(34):
        candy(icing, i*360/34, rng.randrange(130, 205), rng.randrange(180), colors[i%4])
    for i, (x, y) in enumerate([(178, 238), (161, 275), (215, 280),
                                (1054, 507), (1090, 521), (1120, 470)]):
        candy(page.group(at=(x, y)), 0, 0, rng.randrange(180), (PINK, BLUE, WHITE)[i%3])
    return page.freeze()


def pool():
    page = n.Scene(1280, 720, fps=24, background=AQUA)
    water = page.group()
    water.x.linear([(0, -40), (59, 22)], fill="freeze")
    for y in range(-50, 880, 126):
        for x in range(-110, 1460, 132):
            tile = water.group(at=(x, y))
            tile.path("M0 0 Q22 76 0 126").stroke(
                "#98F8FC77", width=5)
            tile.path("M0 0 Q72 -24 132 0").stroke("#98F8FC77", width=5)
    for x in [144, 1056]:
        for y in [135, 423]:
            ripple = water.group(at=(x, y))
            ripple.path("M-65 5 Q-9 -22 69 2").stroke("#E1FFFFCC", width=9, cap="round")
            ripple.path("M-9 26 Q25 14 50 22").stroke("#E1FFFFCC", width=6, cap="round")
    drift = page.group(at=(1066, 248))
    drift.y.linear([(0, 248), (59, 148)], fill="freeze")
    drift.circle(at=(9, 13), r=97, fill="#10629755")
    ball = drift.group()
    ball.rotation.linear([(0, 0), (59, 93)], fill="freeze")
    ball.circle(at=(0, 0), r=99, fill=WHITE)
    for i, paint in enumerate((RED, BLUE, YELLOW)):
        ball.group(rotation=i*120).path(
            "M0 0 Q38 -43 0 -99 C36 -99 67 -81 86 -49 Q25 -35 0 0 Z", fill=paint)
    ball.circle(at=(0, 0), r=13, fill=WHITE)
    floatie = page.group(at=(640, 360))
    floatie.y.linear([(0, 376), (12, 360), (40, 336), (59, 355)], fill="freeze")
    floatie.group(at=(13, 23)).path(RING).stroke("#10629755", width=161)
    ring = floatie.group()
    ring.rotation.linear([(0, -36), (59, 82)], fill="freeze")
    paint = ring.path(RING)
    paint.stroke(WHITE, width=152)
    for i in range(4):
        start = i/4 - 1/16
        paint.stroke(RED, width=152, start=start, end=start+1/8)
        paint.stroke("#8C143440", width=152, start=start, end=start+0.012)
        paint.stroke("#FFFFFFBB", width=12, cap="round", start=start+0.03, end=start+0.092)
    return page.freeze()
