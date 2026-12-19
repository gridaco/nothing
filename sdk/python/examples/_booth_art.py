"""Miso, a calico cat in a photo booth. Original vector artwork, CC0."""

from itertools import pairwise
from math import cos, radians, sin

import nothing as n
from nothing.edit import Composition, Shot

INK, BLACK = "#30212EFF", "#201927FF"
FUR, SHADE, MILK = "#FFF3D9FF", "#F2C59BFF", "#FFFDF4FF"
GINGER, GOLD, RED = "#FF8B32FF", "#FFE151FF", "#F33841FF"
BLUSH, ROSE, SKY = "#FF9B98FF", "#FF6476FF", "#65DCD6FF"


def oval(g, x, y, rx, ry, color):
    g.group(at=(x, y), scale=(rx, ry)).circle(at=(0, 0), r=1, fill=color)


def stroke(g, path, width, color=INK):
    return g.path(path).stroke(color, width=width, cap="round", join="round")


def patch(g, path, color, width=11):
    g.path(path, fill=color).stroke(INK, width=width, cap="round", join="round")


def move(prop, *keys):
    prop.linear(keys, fill="freeze")


def spark(g, x, y, r, color=MILK):
    star = g.group(at=(x, y), scale=(r, r))
    star.path("M0 -1 Q.06 -.08 .78 0 Q.06 .08 0 1 Q-.06 .08 -.78 0 Q-.06 -.08 0 -1 Z",
              fill=color)
    return star


def backdrop(scene):
    # The clouds keep moving through both blinks.
    for x, y, s in [(32, 377, .83), (1070, 251, 1.2), (203, 846, 1.6)]:
        cloud = scene.group(at=(x, y), scale=(s, s))
        move(cloud.x, (0, x-90), (96, x+100))
        cloud.path("M-200 37 Q-206 -11 -131 -12 C-109 -87 -5 -97 25 -36 "
                   "Q105 -71 130 -4 Q176 -5 192 37Z", fill="#A6EEE0FF")
    for i, (x, y, r) in enumerate([(124, 218, 42), (981, 434, 47), (740, 90, 32),
                                   (62, 545, 33), (1014, 598, 25), (385, 130, 19)]):
        flash = spark(scene, x, y, r, GOLD if i%2 else MILK)
        t = (7*i) % 16
        move(flash.rotation, (0, -10), (96, 17))
        for axis in (flash.scale_x, flash.scale_y):
            move(axis, *((t+10*j, r*(.32 if j%2 else 1)) for j in range(10)))


def ear(head, side):
    hinge = head.group(at=(side*201, -147), scale=(side, 1))
    color = GINGER if side == -1 else "#514054FF"
    patch(hinge, "M-150 0 C-124 -54 51 -222 99 -214 "
                 "C140 -203 144 -25 124 71 L113 120 Z", color, 13)
    hinge.path("M-56 3 Q-10 -85 79 -151 Q105 -98 84 62 Z", fill=BLUSH)
    hinge.path("M-34 -11 Q29 -75 68 -94 Q89 -41 77 33 Z", fill=ROSE)
    hinge.path("M5 1 Q21 -43 54 -58 L53 -37 L75 -50 L65 15 Z", fill=FUR)
    return hinge


def face(head):
    patch(head, "M-321 -97 C-251 -278 219 -315 321 -97 "
          "C366 6 392 2 372 25 L396 35 L371 56 L399 76 L369 89 "
          "C352 296 -326 313 -366 100 L-395 80 L-369 64 L-397 48 L-373 34 "
          "C-385 12 -356 -27 -321 -97 Z", FUR, 13)
    head.path("M-364 95 Q-301 217 -25 209 Q255 204 365 83 "
              "C356 291 -328 306 -364 95 Z", fill=SHADE)
    # Follow the outer brow so the left ear and the patch meet.
    head.path("M-318 -94 C-280 -186 -147 -239 -46 -239 "
              "Q-56 -99 -181 -83 Q-291 -64 -338 -44 Z", fill=GINGER)
    head.path("M-253 -163 Q-194 -117 -179 -129 Q-168 -140 -225 -184 Z", fill="#CF592CFF")
    head.path("M-190 -203 Q-126 -150 -114 -169 Q-109 -182 -156 -216 Z", fill="#CF592CFF")
    for side in (-1, 1):
        cheek = head.group(scale=(side, 1))
        oval(cheek, 235, 83, 65, 30, BLUSH)
        for x in (212, 239, 266):
            stroke(cheek, f"M{x} 74 L{x-8} 91", 6, ROSE)
        stroke(cheek, "M310 54 Q375 37 425 42", 9)
        stroke(cheek, "M306 91 Q372 96 415 119", 9)
        stroke(cheek, "M93 -85 Q119 -105 148 -92", 10)

    patch(head, "M-44 99 C-39 160 34 174 44 99 L0 87 Z", ROSE, 9)
    stroke(head, "M-74 81 Q-58 122 0 86 Q54 125 76 81", 12)
    stroke(head, "M0 64 L0 85", 11)
    head.path("M-25 50 C-25 33 26 35 26 49 Q22 64 0 72 Q-19 65 -25 50 Z", fill=INK)


def eyes(head):
    opened, closed = head.group(), head.group(opacity=0)
    for side in (-1, 1):
        x = side*148
        eye = opened.group(at=(x, 0))
        oval(eye, 0, 0, 59, 72, BLACK)
        oval(eye, 1, 15, 44, 48, "#77504CFF")
        oval(eye, 0, -1, 46, 53, BLACK)
        eye.circle(at=(-18, -29), r=17, fill=MILK)
        eye.circle(at=(22, 22), r=9, fill=MILK)
        stroke(closed.group(at=(x, 8)), "M-50 11 Q-6 -42 50 11", 20)
    return opened, closed


def collar(body):
    patch(body, "M-275 460 Q-271 65 0 47 Q270 74 275 460 Z", FUR, 14)
    knot = body.group(at=(5, 136))
    patch(knot, "M0 8 Q-93 -61 -144 -23 Q-179 56 -133 100 Q-82 100 0 38 "
          "Q106 118 145 83 Q171 11 140 -27 Q84 -43 0 8 Z", RED, 12)
    for side in (-1, 1):
        fold = knot.group(scale=(side, 1))
        fold.path("M26 16 L99 7 L41 35 L88 54 L35 47 Z", fill="#AE1E3AFF")
    knot.circle(at=(0, 31), r=51, fill=INK)
    knot.circle(at=(0, 31), r=40, fill=GOLD)
    knot.circle(at=(0, 47), r=10, fill=INK)
    stroke(knot, "M0 47 L0 71", 6)
    stroke(knot, "M-24 20 Q-20 6 -5 6", 8, MILK)


def paw(parent):
    patch(parent, "M-105 401 L-104 24 C-139 -18 -121 -95 -76 -88 "
          "C-64 -153 24 -151 38 -104 C99 -127 142 -45 109 21 "
          "L116 401 Z", FUR, 13)
    for x, y in [(-76, -41), (-18, -82), (65, -54)]:
        oval(parent, x, y, 21, 26, BLUSH)
    parent.path("M-60 27 C-56 5 -29 4 -21 -17 Q-2 -46 24 -17 "
                "C38 8 77 18 60 51 C47 77 14 52 -7 59 Q-67 75 -60 27 Z", fill=ROSE)


def portrait():
    scene = n.Scene(1080, 1080, fps=24, background=SKY)
    backdrop(scene)
    cat = scene.group(at=(540, 717))
    move(cat.y, (0, 1030), (6, 1006), (12, 675), (16, 729), (21, 717),
         (32, 706), (43, 724), (56, 706), (68, 717), (82, 704), (96, 717))
    tail = cat.group(at=(-226, 392))
    move(tail.rotation, (0, -25), (16, -8), (32, 7), (53, -7), (71, 4), (96, -12))
    patch(tail, "M34 6 Q-21 -175 -106 -261 C-166 -332 -271 -255 -202 -172 "
          "Q-132 -105 -112 25 Z", GINGER, 13)
    tail.path("M-205 -185 L-106 -252 L-86 -231 L-177 -153 Z", fill="#CC5542FF")
    collar(cat)
    tilt = cat.group(at=(-14, -135))
    move(tilt.rotation, (0, -9), (14, 2), (22, -4), (35, -4), (45, -15),
         (50, -12), (59, 8), (64, 6), (72, 6), (96, 0))
    head = tilt.group()
    ears = [ear(head, side) for side in (-1, 1)]
    face(head)
    opened, closed = eyes(head)
    elbow = cat.group(at=(300, 350))
    move(elbow.y, (0, 854), (29, 854), (36, 302), (40, 355), (49, 333), (70, 340), (96, 360))
    move(elbow.rotation, (0, 1), (33, 1), (40, 16), (48, -2), (56, 17),
         (63, -1), (70, 10), (76, 7), (96, 0))
    paw(elbow.group(at=(0, -290)))
    return scene, head, ears, opened, closed


SNAP, END = 70, 132


def finder():
    scene = n.Scene(1080, 1080, fps=24)
    for x in (1, -1):
        for y in (1, -1):
            corner = scene.group(at=(540 - x*481, 540 - y*481), scale=(x, y))
            stroke(corner, "M0 102 L0 14 Q0 0 14 0 L102 0", 13, MILK)
    timer = scene.group(at=(540, 120))
    timer.circle(at=(0, 0), r=83, fill=MILK)
    timer.circle(at=(0, 0), r=74, fill=RED)
    digits = timer.text("3", at=(0, 40), size=115, weight=900,
                        font="Avenir Next", anchor="middle", fill=MILK)
    digits.value.hold([(0, "3"), (26, "2"), (48, "1")], fill="freeze")
    for axis in timer.scale_x, timer.scale_y:
        move(axis, (0, .72), (4, 1.13), (9, 1), (23, .95), (26, .67), (29, 1.12),
             (34, 1), (45, .95), (48, .67), (51, 1.12), (56, 1), (67, 1), (70, .72))
    return scene.freeze()


def desk():
    scene = n.Scene(1080, 1080, fps=24, background="#FFBD48FF")
    for v in range(0, 1081, 156):
        for rotation in (0, 90):
            scene.group(at=(540, 540), rotation=rotation).rect(
                at=(v-540, 0), width=78, height=1080, fill="#FFFA9070")
    for x, y, r in [(80, 210, 44), (58, 288, 26), (997, 864, 66), (1021, 769, 32)]:
        star = spark(scene, x, y, r)
        for axis in star.scale_x, star.scale_y:
            move(axis, (0, 0), (16, 0), (24, 1.3*r), (30, r), (48, .7*r), (61, r))
    return scene.freeze()


def paper():
    scene = n.Scene(800, 930, fps=24)
    scene.rect(at=(408, 474), width=780, height=902, radius=7, fill="#B84B3677")
    scene.rect(at=(390, 451), width=780, height=902, radius=7, fill=MILK)
    scene.text("Miso", at=(349, 864), size=114, font="Bradley Hand", weight=700,
               anchor="middle", fill=INK)
    heart = scene.group(at=(510, 824), rotation=10)
    heart.path("M0 32 C-98 -30 -20 -68 0 -24 C24 -68 89 -24 0 32 Z", fill=RED)
    for axis in heart.scale_x, heart.scale_y:
        move(axis, (0, 0), (23, 0), (28, 1.28), (32, .94), (36, 1))
    return scene.freeze()


def tape():
    scene = n.Scene(1080, 1080, fps=24)
    strip = scene.group(at=(503, 111), rotation=-2)
    strip.path("M-176 -44 L176 -44 L166 -32 L175 -18 L169 -7 L177 6 "
               "L166 22 L176 32 L166 44 L-170 44 L-176 30 L-165 15 "
               "L-174 3 L-166 -9 L-175 -21 L-167 -32 Z", fill="#FF5142EA")
    for x in range(-144, 145, 48):
        for y in (-20, 20):
            strip.circle(at=(x, y), r=7, fill="#FFCE96FF")
    move(strip.scale_x, (0, 0), (4, 1.08), (7, 1))
    return scene.freeze()


def print_photo(film, take):
    # Keep the live reference to Miso. Every exposure reads the shutter frame.
    start = SNAP + 1
    slide = [(start, -995), (78, 24), (82, 170), (86, 124), (90, 130), (END, 130)]
    backing = film.place(Shot("paper", paper(), frames=END-start), start=start,
                         duration=END-start, at=(99, 130), rotation=-6)
    backing.y.linear(slide, fill="freeze")

    angle = radians(-6)
    dx, dy = 30 * (cos(angle) - sin(angle)), 30 * (sin(angle) + cos(angle))
    for (a, y0), (b, y1) in pairwise(slide):
        for frame in range(a, b):
            y = y0 + (y1-y0)*(frame-a)/(b-a)
            film.place(take, start=frame, duration=1, source_start=SNAP, rotation=-6,
                       at=(99 + dx, y + dy), scale=(2/3, 2/3))


def save(folder, portrait, *, sound=False):
    take = Shot("miso", portrait, frames=96)
    film = Composition(1080, 1080, fps=24)
    film.place(take, start=0, duration=SNAP+1)
    film.place(Shot("timer", finder(), frames=SNAP+1), start=0, duration=SNAP+1)
    duration = END - SNAP - 1
    film.place(Shot("desk", desk(), frames=duration), start=SNAP+1, duration=duration)
    print_photo(film, take)
    film.place(Shot("tape", tape(), frames=END-90), start=90, duration=END-90)
    flash = n.Scene(1080, 1080, fps=24, background="#FFFFFFFF")
    light = film.place(Shot("flash", flash.freeze(), frames=10), start=71, duration=10)
    move(light.opacity, (71, 1), (73, 1), (79, 0))
    folder.mkdir(parents=True)
    for name, data in film.files().items():
        (folder / name).write_bytes(data)
    cover = Composition(1080, 1080, fps=24)
    cover.place(take, start=0, duration=1, source_start=SNAP)
    (folder / "thumbnail.nothing").write_bytes(cover.files()["main.nothing"])
    if sound:
        from _booth_foley import record

        record(folder / "camera.wav", shutter=SNAP, frames=END)
    (folder / "composition.timeline").write_text(
        '#timeline 0.9\ncomposition fps 24/1 size 1080x1080\n'
        'marker quick at 20f "First blink"\n'
        f'marker photo at {SNAP}f "Shutter"\n'
        'marker print at 110f "The print"\n'
        f'[0,{END}) V1 main.nothing\n'
        + (f'[0,{END}) A1 camera.wav\n' if sound else ''), encoding="utf-8")
