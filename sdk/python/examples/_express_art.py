"""A twilight crossing. Original vector artwork for Nothing (CC0)."""

from math import sin
from random import Random

import nothing as n


def _bar(g, x, y, w, h, ink, radius=0):
    g.rect(at=(x, y), width=w, height=h, fill=ink, radius=radius)


def _wash(scene, stops):
    for (top, a), (bottom, b) in zip(stops, stops[1:]):
        for y in range(top, bottom, 2):
            t = (y - top) / (bottom - top)
            rgb = bytes(round(i + t*(j - i)) for i, j in zip(a, b))
            _bar(scene, 640, y + 1, 1280, 2, "#" + rgb.hex() + "FF")


def _slide(scene, start, end):
    layer = scene.group()
    layer.x.linear([(0, start), (95, end)], fill="freeze")
    return layer


def _sky(scene):
    _wash(scene, [(0, (13, 16, 55)), (180, (39, 42, 103)), (270, (75, 71, 145)),
                  (330, (139, 96, 173)), (388, (245, 142, 156)), (448, (255, 205, 145)),
                  (548, (255, 229, 180)), (588, (195, 119, 166)), (640, (90, 81, 155)),
                  (720, (30, 35, 86))])
    rng = Random(14)
    for _ in range(98):
        x, y = rng.randrange(1280), rng.randrange(319)
        if not (196 < x < 1084 and 84 < y < 300):
            scene.circle(at=(x, y), r=rng.uniform(0.5, 1.7), fill="#E9E4FFAA")
    for i, xy in enumerate([(74, 188), (171, 65), (414, 39), (954, 63), (1216, 211)]):
        star = scene.group(at=xy)
        star.opacity.linear([(f, 0.63 + 0.36*sin(f/9 + i*3)) for f in range(0, 96, 5)])
        star.path("M0 -8 Q1 -1 6 0 Q1 1 0 8 Q-1 1 -6 0 Q-1 -1 0 -8 Z", fill="#FFFFE5FF")
    moon = scene.group(at=(1146, 123))
    for r in range(43, 140, 3):
        moon.circle(at=(0, 0), r=r, fill="#FFD5AD03")
    moon.path("M-5 -43 C-35 -5 8 33 43 6 C34 55 -37 54 -43 6 Q-47 -32 -5 -43 Z",
              fill="#FFF3C2FF")
    clouds = _slide(scene, -18, 17)
    for x, y, size in [(90, 281, 1.2), (523, 354, 0.8), (865, 337, 0.5), (1180, 309, 1.4)]:
        cloud = clouds.group(at=(x, y), scale=(size, size))
        cloud.path("M-189 0 Q-139 -7 -83 -5 Q-44 -15 -9 -12 Q42 -33 95 -12 "
                   "Q137 -11 188 0 Z", fill="#FFABBB58")
        cloud.path("M-213 0 L38 -2 L188 0 L-74 3 Z", fill="#FFD4AF82")
        cloud.path("M-98 9 L36 6 L128 8 Z", fill="#FFD4AF82")


def _valley(scene):
    hills = _slide(scene, 6, -6)
    hills.path("M-20 312 L102 346 L163 331 L335 395 L422 357 L447 361 L495 341 "
               "L567 378 L607 371 L726 424 L969 340 L1020 349 L1164 289 L1300 322 "
               "L1300 530 L-20 530 Z", fill="#A869A8FF")
    hills.path("M495 341 L567 378 L607 371 L726 424 L602 392 L561 395 Z", fill="#EB93AAFF")
    hills.path("M1164 289 L1116 335 L1036 343 Z", fill="#EB93AAFF")
    glow = hills.group(at=(682, 461), scale=(1.6, 0.81))
    for r in range(80, 268, 4):
        glow.circle(at=(0, 0), r=r, fill="#FFB65305")
    hills.path("M-20 333 L53 315 L85 321 L158 277 L272 351 L298 348 L419 407 "
               "L470 399 L664 459 L812 415 L843 419 L1102 331 L1131 338 L1300 266 "
               "L1300 521 L-20 521 Z", fill="#625199FF")
    hills.path("M158 277 L272 351 L298 348 L419 407 L247 367 L217 339 L196 340 Z", fill="#9263A4FF")
    hills.path("M1102 331 L1035 380 L827 433 Z", fill="#9263A4FF")
    town = _slide(scene, 14, -14)
    rng = Random(7)
    for x in range(532, 1336, 23):
        y = round(433 - 0.095*(x-532) + rng.uniform(-28, 25))
        _bar(town, x, y + 51, rng.randrange(18, 41), 102, "#604780FF")
        for j in range(4):
            _bar(town, x + rng.choice([-6, 1, 8]), y + rng.randrange(2, 14)*5,
                 4, 2, "#FFC399DB")
    tower = town.group(at=(1035, 361))
    tower.path("M-30 111 Q-5 37 -4 -14 L-1 -14 L0 -67 L2 -14 L5 -14 "
               "Q5 39 30 111 Z", fill="#352D66FF")
    for y, w in [(-9, 19), (-2, 23), (16, 12)]:
        _bar(tower, 0, y, w, 7, "#352D66FF")
        _bar(tower, 0, y-1, w-2, 2, "#FFDB91FF")
    tower.circle(at=(0, -66), r=2, fill="#FF8181FF")
    town.path("M-30 353 Q87 346 233 416 Q362 414 551 474 L697 482 "
              "Q1136 403 1320 380 L1320 548 L-30 548 Z", fill="#39316AFF")
    for _ in range(83):
        x = rng.randrange(330)
        _bar(town, x, 392 + x*0.2 + rng.randrange(45), rng.randrange(2, 8), 2, "#FFB574EC")
    for _ in range(162):
        x, y = rng.randrange(-20, 1310), rng.randrange(514, 548)
        _bar(town, x, y, rng.randrange(2, 9), 3, rng.choice(["#FFAB74FF", "#FFE4A5FF"]))
        if y > 534:
            _bar(town, x, 1096-y, 5, 4, "#FFF2ADBA")


    _ripples(town, 550, 623, "#FFD6B56C")


def _ripples(water, top, bottom, color):
    rng = Random(top)
    for i in range(51):
        x, y = rng.randrange(-20, 1300), rng.randrange(top, bottom)
        line = water.group(at=(x, y))
        line.x.linear([(f, x + 10*sin(f/14 + i)) for f in [*range(0, 91, 10), 95]])
        _bar(line, 0, 0, rng.randrange(9, 64), 2, color, 1)


def _viaduct(scene):
    bridge = _slide(scene, 29, -29)
    arch = "M-119 0 L-109 -48 C-96 -135 96 -135 109 -48 L119 0"
    for scale, ink in [(-0.46, "#17184897"), (1, "#191940FF")]:
        row = bridge.group(at=(0, 623), scale=(1, scale))
        for x in range(-128, 1500, 256):
            span = row.group(at=(x, 0))
            span.path(arch + " L128 0 L128 -145 L-128 -145 L-128 0 Z", fill=ink)
            if scale > 0:
                span.path(arch).stroke("#403267FF", width=7)
                span.path("M-107 -48 C-94 -132 97 -132 110 -48").stroke("#DC827BFF", width=2)
                for y, w, h in [(-49, 48, 7), (-7, 44, 14), (-135, 53, 13)]:
                    _bar(span, 128, y, w, h, ink)
                    _bar(span, 128, y-h/2, w, 2, "#4B3864FF")
                _bar(span, 128, -26, 22, 36, "#282453FF")
                span.path("M-8 -120 L8 -120 L5 -107 L-5 -107 Z", fill="#674267FF")
    for x in range(-128, 1500, 128):
        _bar(bridge, x, 488, 7, 7, "#FFB572FF", 3)
        bridge.circle(at=(x, 488), r=11, fill="#FF9A6423")
        _bar(bridge, x+3, 685, 19, 3, "#FFB5726C", 1)
    for x in range(0, 1500, 256):
        _bar(bridge, x, 624, 99, 3, "#181942FF", 1)
        _bar(bridge, x+9, 640, 82, 2, "#A375B7A3", 1)
    for x in range(-128, 1500, 32):
        _bar(bridge, x, 464, 3, 22, "#191940FF")
    for y, h, ink in [(454, 2, "#191940FF"), (476, 8, "#12152FFF"),
                      (480, 2, "#FFAD7CFF"), (496, 3, "#352756FF")]:
        _bar(bridge, 640, y, 1440, h, ink)


def _express(scene):
    train = _slide(scene, 243, 1700)
    navy, scarlet, cream = "#161536FF", "#E33750FF", "#FFE4BCFF"
    train.path("M-778 424 L-56 424 L-16 459 L-28 473 L-808 473 Z", fill=navy)
    rng = Random(16)
    for i in range(3):
        car = train.group(at=(-205 - i*213, 440))
        _bar(car, 0, -29, 110, 9, "#53304EFF", 4)
        _bar(car, 0, 0, 209, 58, cream, 7)
        _bar(car, 0, 14, 209, 29, scarlet, 5)
        _bar(car, 0, 13, 209, 3, "#FFBD73FF")
        _bar(car, 0, -7, 209, 25, "#41213AFF")
        _bar(car, 0, 25, 209, 5, "#902248FF")
        for sign in (-1, 1):
            _bar(car, sign*91, 2, 17, 44, "#B52348FF", 2)
            _bar(car, sign*91, -7, 11, 18, "#FFC96DFF", 2)
            _bar(car, sign*95, 9, 2, 5, cream, 1)
        for j in range(8):
            x = -70 + 20*j
            _bar(car, x, -7, 16, 17, "#FFB350FF", 3)
            _bar(car, x, -9, 15, 12, "#FFF2ABFF" if (j+i) % 3 else "#FFD179FF", 2)
            if rng.random() < 0.42:
                car.circle(at=(x+2, -6), r=3.5, fill="#964244FF")
                _bar(car, x+1, -1, 11, 6, "#964244FF", 3)
            for y, ink in [(258, "#F66B716E"), (269, "#FFCE829A")]:
                _bar(car, x, y + rng.randrange(-4, 5), rng.randrange(9, 42), 3, ink, 1)
    for x, direction in [(0, 1), (-836, -1)]:
        cab = train.group(at=(x, 0), scale=(direction, 1))
        cab.path("M-104 411 C-66 411 -62 432 -25 440 Q4 449 0 461 "
                 "Q-3 469 -30 469 L-104 469 Z", fill=cream)
        cab.path("M-104 425 C-61 425 -37 450 -2 452 Q9 469 -30 469 L-104 469 Z", fill=scarlet)
        cab.path("M-91 416 C-72 416 -61 429 -42 436 C-64 434 -91 435 -91 416 Z", fill=navy)
        cab.path("M-104 451 L-4 458 L-104 455 Z", fill="#FFBD73FF")
        cab.path("M-104 463 L-2 463 Q-4 469 -28 469 L-104 469 Z", fill="#902248FF")
    for size in range(30, 202, 9):
        train.path(f"M-9 452 L{size} {452-size/7} L{size} 471 L-9 458 Z", fill="#FFE98A05")
    for r in range(6, 66, 2):
        train.circle(at=(-9, 454), r=r, fill="#FFA3440A")
    _bar(train, -9, 454, 20, 7, "#FFFFCBFF", 4)
    _bar(train, -826, 454, 17, 6, "#FF9773FF", 3)
    for w, y in [(49, 695), (25, 704), (68, 710)]:
        _bar(train, -9, y, w, 3, "#FFDE97AE", 1)


def _banks(scene):
    for distance, ink in [(50, "#20204BFF"), (106, "#0E1130FF")]:
        bank = _slide(scene, distance, -distance)
        for x, size in [(-60, 1.7), (8, 1.3), (73, 0.9), (138, 0.55), (196, 0.35),
                        (1067, 0.24), (1143, 0.48), (1192, 0.82), (1257, 1.27), (1353, 1.9)]:
            tree = bank.group(at=(x, 732), scale=(size, size*distance/106))
            tree.path("M0 -187 Q8 -147 28 -128 L17 -131 Q29 -105 41 -97 L21 -101 "
                      "Q30 -78 56 -57 L32 -63 L80 0 L-88 0 L-35 -62 L-49 -58 "
                      "Q-32 -77 -25 -101 L-37 -96 L-16 -132 L-25 -129 Q-9 -153 0 -187 Z", fill=ink)


def backdrop():
    scene = n.Scene(1280, 720, fps=24, background="#0D1037FF")
    _sky(scene)
    _valley(scene)
    _viaduct(scene)
    _express(scene)
    # Near ripples break up the reflected arches and passing windows.
    _ripples(_slide(scene, 29, -29), 625, 720, "#CAA9FF58")
    _banks(scene)
    return scene
