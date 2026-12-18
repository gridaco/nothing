"""The Coast Line. Original vector artwork and nonmusical effects for Station."""

from array import array
from io import BytesIO
from random import Random
import sys
import wave

from nothing import Scene


INK = "#122D40FF"
SEA = "#167984FF"
MINT = "#70CEC2FF"
PAPER = "#FFF2D6FF"
RED = "#F44F37FF"
GOLD = "#FFBD46FF"


def page():
    return Scene(1280, 720, fps=24)


def box(parent, x, y, w, h, color, radius=0):
    return parent.rect(at=(x, y), width=w, height=h, fill=color, radius=radius)


def text(parent, copy, x, y, size, color, *, anchor="middle"):
    return parent.text(copy, at=(x, y), font="Avenir Next", weight=700, size=size,
                       anchor=anchor, fill=color)


def coast(travel, *, evening=False):
    scene = page()
    box(scene, 640, 360, 1280, 720, "#FFA975FF" if evening else "#FFDBA3FF")
    scene.circle(at=(883, 266), r=156, fill=PAPER)
    birds = scene.group()
    birds.x.linear([(0, 0), (119, 124)], fill="freeze")
    for x, y, s in [(721, 104, 1), (797, 70, .76), (831, 120, .59)]:
        birds.group(at=(x, y), scale=(s, s)).path(
            "M-30 1 Q-16 -3 0 12 Q11 -5 35 -10 Q13 -1 2 21 L-2 21 Q-11 6 -30 1Z", fill=INK)
    hill = scene.group()
    hill.x.linear([(0, 0), (119, -travel * .28)], fill="freeze")
    hill.path("M-20 430 V268 Q94 211 330 343 Q409 387 497 381 "
              "C619 385 651 312 762 353 Q853 395 1120 430Z", fill="#E98761FF")
    hill.path("M-20 430 V329 Q113 282 341 377 Q424 412 650 425 Z", fill=SEA)
    box(scene, 640, 572, 1280, 296, SEA if evening else MINT)
    rng = Random(17)
    for j in range(4):
        waves = scene.group()
        waves.x.linear([(0, 0), (119, -(travel + 72) * (1 + j * .24))], fill="freeze")
        for x in range(-50, 2000, 114):
            box(waves, x + rng.randrange(80), 434 + 14*j + rng.randrange(80),
                rng.randrange(20, 104), 4, "#FFF6CD95", 2)
    for i in range(9):
        box(scene, 894 + rng.randrange(-61, 62), 427 + i*14, 179 - 14*i, 6, PAPER, 3)
    island = scene.group(at=(1110, 438))
    island.x.linear([(0, 1110), (119, 1110 - travel)], fill="freeze")
    island.path("M-182 0 Q-116 -62 -57 -51 Q-22 -105 78 -57 L165 0Z", fill=INK)
    island.path("M-42 -52 L-24 -191 H24 L38 -52Z", fill=PAPER).stroke(INK, width=6)
    island.path("M-32 -107 L-27 -145 H25 L29 -107Z", fill=RED)
    box(island, 0, -212, 42, 40, GOLD)
    for x in (-21, 21):
        box(island, x, -212, 6, 40, INK)
    box(island, 0, -192, 77, 11, INK)
    island.path("M-38 -231 L0 -258 L38 -231Z", fill=RED)
    return scene


def crossing(close):
    scene = coast(215 if close else 32)
    if not close:
        text(scene, "The Coast Line", 87, 182, 88, INK, anchor="start")
        text(scene, "L I M I T E D    E X P R E S S      /      0 7", 92, 235, 23, INK, anchor="start")
    for x in range(70, 1340, 227):
        box(scene, x, 661, 37, 158, INK)
    box(scene, 640, 594, 1280, 46, INK)
    box(scene, 640, 589, 1280, 5, SEA)
    scale = 2.25 if close else .79
    train = scene.group(at=(0, 571), scale=(scale, scale))
    train.x.linear([(0, 280 if close else 45), (89 if close else 119, 3050 if close else 1530)],
                   fill="freeze")
    for i in range(5):
        car = train.group(at=(-409*i, 0))
        for x in (-338, -70):
            box(car, x, -13, 67, 26, INK, 12)
        box(car, -200, -82, 400, 129, RED, 20)
        box(car, -200, -96, 400, 82, PAPER, 12)
        for x in range(-360, 0, 65):
            box(car, x, -100, 46, 42, INK, 6)
            box(car, x + 5, -110, 26, 5, SEA, 2)
        box(car, -200, -38, 400, 5, GOLD)
    nose = train.group()
    nose.path("M-40 -146 H2 Q48 -146 79 -87 Q116 -18 60 -18 H-40Z", fill=RED)
    nose.path("M-40 -137 H9 Q38 -137 67 -84 L80 -55 H-40Z", fill=PAPER)
    nose.path("M-10 -123 H32 Q54 -112 70 -78 H-10Z", fill=INK)
    box(nose, 59, -43, 36, 11, GOLD, 5)
    if close:
        poles = scene.group()
        poles.x.linear([(0, 0), (89, -3610)], fill="freeze")
        for x in range(490, 5120, 1150):
            box(poles, x, 360, 44, 720, INK)
            box(poles, x, 230, 95, 14, INK)
    return scene.freeze()


def sign(keys):
    scene = page()
    box(scene, 640, 360, 1280, 720, INK)
    box(scene, 180, 146, 95, 60, RED, 30)
    text(scene, "07", 180, 158, 34, PAPER)
    text(scene, "C O A S T    L I N E", 259, 157, 28, PAPER, anchor="start")
    text(scene, "E X P R E S S", 1146, 157, 26, MINT, anchor="end")
    text(scene, "Next stop", 135, 259, 44, MINT, anchor="start")
    letters = scene.group()
    letters.y.linear([(0, 45), (8, 0), (12, 4), (17, 0)], fill="freeze")
    letters.opacity.linear([(0, 0), (7, 1)], fill="freeze")
    text(letters, "East Harbor", 122, 421, 164, PAPER, anchor="start")
    # The goal and the rail stay fixed. Only the amber disc follows the keyed edge.
    box(scene, 640, 541, 966, 14, SEA)
    scene.circle(at=(1123, 541), r=32, fill=PAPER)
    scene.circle(at=(1123, 541), r=26, fill=INK)
    bar = scene.rect(at=(157, 541), anchor=(0, .5), width=460, height=14, fill=RED)
    bar.width.linear(keys, fill="freeze")
    scene.circle(at=(157, 541), r=14, fill=PAPER)
    bar.circle(uv=(1, .5), r=19, fill=GOLD)
    text(scene, "Central", 135, 615, 30, PAPER, anchor="start")
    text(scene, "East Harbor", 1146, 615, 30, PAPER, anchor="end")
    return scene.freeze()


def window():
    scene = coast(420)
    scene.path("M0 0H1280V720H0Z M140 64H1140 Q1216 64 1216 140V543 "
               "Q1216 619 1140 619H140 Q64 619 64 543V140 Q64 64 140 64Z",
               fill=INK, fill_rule="evenodd")
    box(scene, 640, 623, 1100, 10, SEA, 5)
    return scene.freeze()


def caption():
    scene = page()
    text(scene, "Last stop. Then the sea.", 640, 685, 36, PAPER)
    return scene.freeze()


def harbor():
    scene = coast(67, evening=True)
    title = scene.group(at=(0, 0))
    title.opacity.linear([(0, 0), (18, 1)], fill="freeze")
    text(title, "East Harbor", 81, 222, 106, INK, anchor="start")
    text(title, "T H E    E N D", 89, 122, 27, INK, anchor="start")
    boat = scene.group(at=(0, 566))
    boat.x.linear([(0, 400), (119, 679)], fill="freeze")
    boat.path("M-113 0H117L62 42H-74Z", fill=INK)
    boat.path("M-7 -166V-10H-100Z", fill=PAPER)
    boat.path("M5 -113V-10H90Z", fill=RED)
    return scene.freeze()


def noise(*, air):
    """Independent left and right rail wash and one short air vent."""
    rng = Random(7 if air else 23)
    pairs = array("h")
    previous = [0., 0.]
    count = (12 if air else 504) * 2000
    for i in range(count):
        envelope = min(1, i / 900, (count - i) / (count if air else 18000))
        for side in (0, 1):
            previous[side] += (.8 if air else .035) * (rng.uniform(-1, 1) - previous[side])
            pairs.append(round(previous[side] * envelope * (4900 if air else 2400)))
    if sys.byteorder != "little":
        pairs.byteswap()
    buffer = BytesIO()
    with wave.open(buffer, "wb") as wav:
        wav.setparams((2, 2, 48000, 0, "NONE", ""))
        wav.writeframes(pairs.tobytes())
    return buffer.getvalue()
